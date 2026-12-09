package main

import (
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"slices"
	"strings"
)

// Memoria de sesiones (unicorn-core memory/sessions): un LLM local destila los historiales de
// los agentes en notas por tema. Unicorn hace las corridas y guarda; el Manager prepara lo que
// necesitan (`llama-server`, el modelo y sus flags calibrados), escribe [sessions] en
// unicorn.toml, programa la tarea y muestra lo guardado con `unicorn memory sessions-…`.

// Rango del tope de la memoria de sesiones, igual que config.rs SESSIONS_MB.
const (
	sessionsMinMB    = 300
	sessionsMaxMB    = 3072
	defaultInterval  = 15
	sessionsSetupRel = "memory/sessions-setup.json"
)

// SessionsProject es un proyecto de la memoria de sesiones (store.rs ProjectInfo).
type SessionsProject struct {
	Root     string `json:"root"`
	Topics   int64  `json:"topics"`
	Notes    int64  `json:"notes"`
	Excluded bool   `json:"excluded"`
}

// SessionsRun es lo que dejó la última corrida (run.rs Summary).
type SessionsRun struct {
	Status   string  `json:"status"`
	Reason   *string `json:"reason"`
	Sources  int     `json:"sources"`
	Blocks   int     `json:"blocks"`
	Notes    int     `json:"notes"`
	Failed   int     `json:"failed"`
	Pending  int     `json:"pending"`
	Cleaned  int     `json:"cleaned"`
	Started  int64   `json:"started"`
	Finished int64   `json:"finished"`
}

// CalibrationTrial es cómo le fue a una configuración de `llama-server` (calibrate.rs Trial).
type CalibrationTrial struct {
	Args    []string `json:"args"`
	OK      bool     `json:"ok"`
	Read    *float64 `json:"read"`
	Write   *float64 `json:"write"`
	Seconds float64  `json:"seconds"`
	Error   *string  `json:"error"`
}

type calibration struct {
	Trials []CalibrationTrial `json:"trials"`
	Chosen []string           `json:"chosen"`
}

// sessionsSetup es lo que guarda el Manager aparte de unicorn.toml: el intervalo de la tarea
// y la última calibración (para «volver a lo calibrado»).
type sessionsSetup struct {
	Interval    int         `json:"interval"`
	Calibration calibration `json:"calibration"`
}

// SessionsStatus es run.rs Status más lo del Manager.
type SessionsStatus struct {
	Enabled   bool              `json:"enabled"`
	Server    *string           `json:"server"`
	Model     *string           `json:"model"`
	Args      []string          `json:"args"`
	Missing   *string           `json:"missing"`
	BudgetMB  uint64            `json:"budget_mb"`
	WhileAway bool              `json:"while_away"`
	SizeBytes uint64            `json:"size_bytes"`
	Projects  []SessionsProject `json:"projects"`
	Running   *uint32           `json:"running"`
	LastRun   *SessionsRun      `json:"last_run"`
	// del Manager
	Interval   int                `json:"interval"`
	Calibrated []string           `json:"calibrated"`
	Trials     []CalibrationTrial `json:"trials"`
	Scheduled  bool               `json:"scheduled"`
	// Engine es el `llama-server` de [sessions] (nil si no hay uno o ya no existe).
	Engine *LlamaServer `json:"engine"`
	// DisabledNow: el Manager la acaba de desactivar porque faltaba algo (dice qué en Missing).
	DisabledNow bool `json:"disabled_now"`
}

// SessionsPlan es lo que propone activar: un `llama-server` ya instalado o una build a
// descargar, y el modelo.
type SessionsPlan struct {
	Found []LlamaServer `json:"found"`
	// Build es la build del catálogo para este equipo (nil si no hay para este sistema).
	Build *PlanBuild `json:"build"`
	Model PlanModel  `json:"model"`
}

type PlanBuild struct {
	Tag   string `json:"tag"`
	Name  string `json:"name"`
	Accel string `json:"accel"`
	Size  int64  `json:"size"`
}

type PlanModel struct {
	Name    string `json:"name"`
	Path    string `json:"path"`
	Size    int64  `json:"size"`
	Present bool   `json:"present"`
}

// ---- estado y plan ----

// SessionsStatus pide el estado al binario. Si estaba activada y falta `llama-server` o el
// modelo, la desactiva (los datos quedan) y quita la tarea.
func (s *ManagerService) SessionsStatus() (SessionsStatus, error) {
	var status SessionsStatus
	if err := s.memoryJSON(&status, "sessions-status"); err != nil {
		return status, err
	}
	setup := readSessionsSetup(s.env.home)
	status.Interval = setup.Interval
	status.Calibrated = setup.Calibration.Chosen
	status.Trials = setup.Calibration.Trials
	if status.Enabled && status.Missing != nil {
		if err := s.disableSessions(); err != nil {
			return status, err
		}
		status.Enabled = false
		status.DisabledNow = true
	}
	status.Scheduled = status.Enabled && s.env.schedule.installed()
	if status.Server != nil && fileExists(*status.Server) {
		engine := s.serverInfo(*status.Server)
		status.Engine = &engine
	}
	return status, nil
}

// SessionsPlan dice qué hay instalado y qué se descargaría, con su tamaño.
func (s *ManagerService) SessionsPlan() (SessionsPlan, error) {
	catalog := s.env.llama.catalog
	plan := SessionsPlan{Found: findServers(s.env.home, s.env.llama, s.env.getenv, catalog.Build)}
	if b, ok := catalog.pick(s.env.llama); ok {
		plan.Build = &PlanBuild{Tag: catalog.Tag, Name: b.Name, Accel: b.Accel, Size: b.Size}
		// primero la build propia con la aceleración propuesta: la ventana elige la primera al día
		slices.SortStableFunc(plan.Found, func(a, c LlamaServer) int {
			return boolRank(filepath.Base(filepath.Dir(c.Path)) == b.Accel && c.Own) -
				boolRank(filepath.Base(filepath.Dir(a.Path)) == b.Accel && a.Own)
		})
	}
	file := catalog.Model.Files[0]
	path := filepath.Join(catalog.Model.dir(s.env.home), file.Name)
	info, err := os.Stat(path)
	plan.Model = PlanModel{Name: file.Name, Path: path, Size: file.Size,
		Present: err == nil && info.Size() == file.Size}
	return plan, nil
}

// ---- activar y calibrar ----

// SessionsEnable deja todo listo: `server` es un `llama-server` elegido ("" baja la build del
// catálogo), verifica o descarga el modelo, calibra, escribe [sessions] y programa la tarea.
// La ventana ya mostró los tamaños y pidió confirmación.
func (s *ManagerService) SessionsEnable(server string, interval int) error {
	if !validInterval(interval) {
		return fmt.Errorf("interval must be one of %v", sessionIntervals)
	}
	return s.run(initialLanguage(s.env), func(ui UI) error {
		text := ui.Lang().text
		catalog := s.env.llama.catalog
		if err := ensureLayout(s.env.home); err != nil {
			return err
		}
		var err error
		if server == "" {
			if server, err = s.catalogServer(catalog, ui); err != nil {
				return err
			}
		} else if !fileExists(server) {
			return fmt.Errorf(text("no existe %s", "%s does not exist"), server)
		}
		downloader := modelDownloader{host: s.env.llama.hfHost, client: s.env.llama.client}
		if err := downloader.fetchModel(catalog.Model, s.env.home, ui); err != nil {
			return err
		}
		model := filepath.Join(catalog.Model.dir(s.env.home), catalog.Model.Files[0].Name)
		chosen, err := s.calibrateAndSave(server, model, ui)
		if err != nil {
			return err
		}
		if err := writeSessions(s.env.home, func(t map[string]any) {
			t["enabled"] = true
			t["server"] = server
			t["model"] = model
			t["args"] = chosen
		}); err != nil {
			return err
		}
		if err := s.setInterval(interval); err != nil {
			return fmt.Errorf(text("no se pudo programar la tarea: %w", "could not schedule the task: %w"), err)
		}
		ui.Info(fmt.Sprintf(text("Memoria de sesiones activada: corre cada %d minutos.", "Session memory is on: it runs every %d minutes."), interval))
		return nil
	})
}

// catalogServer reutiliza la build ya bajada si está al día; si no, la descarga.
func (s *ManagerService) catalogServer(catalog llamaCatalog, ui UI) (string, error) {
	b, ok := catalog.pick(s.env.llama)
	if !ok {
		return "", errors.New(ui.Lang().text("no hay una build de llama.cpp para este sistema: elegí un llama-server instalado",
			"there is no llama.cpp build for this system: choose an installed llama-server"))
	}
	existing := filepath.Join(llamaDir(s.env.home), b.Accel, serverName(b.OS))
	if fileExists(existing) && s.env.llama.build(existing) >= catalog.Build {
		ui.Info(fmt.Sprintf(ui.Lang().text("Se usa %s, ya instalado.", "Using %s, already installed."), existing))
		return existing, nil
	}
	return installBuild(s.env.home, b, catalog.Tag, s.env.llama, ui)
}

// SessionsRecalibrate vuelve a probar los flags con el `llama-server` y el modelo de
// [sessions] y deja los nuevos (reemplaza los personalizados).
func (s *ManagerService) SessionsRecalibrate() error {
	return s.run(initialLanguage(s.env), func(ui UI) error {
		cfg := readSessionsConfig(s.env.home)
		if cfg.server == "" || cfg.model == "" {
			return errors.New(ui.Lang().text("primero activá la memoria de sesiones", "turn session memory on first"))
		}
		chosen, err := s.calibrateAndSave(cfg.server, cfg.model, ui)
		if err != nil {
			return err
		}
		return writeSessions(s.env.home, func(t map[string]any) { t["args"] = chosen })
	})
}

// calibrateAndSave corre la escalera de calibración (puede tardar varios minutos), informa
// cada prueba y guarda el resultado; devuelve los flags elegidos.
func (s *ManagerService) calibrateAndSave(server, model string, ui UI) ([]string, error) {
	text := ui.Lang().text
	ui.Info(text("Calibrando llama-server: se prueban configuraciones de la más rápida a la más segura (unos minutos).",
		"Calibrating llama-server: trying settings from the fastest to the safest (a few minutes)."))
	out, err := s.env.memory.long(s.env.home, "memory", "sessions-calibrate", "--server", server, "--model", model)
	if err != nil {
		return nil, err
	}
	var c calibration
	if err := json.Unmarshal(out, &c); err != nil {
		return nil, err
	}
	for _, t := range c.Trials {
		if t.OK {
			ui.Info(fmt.Sprintf(text("  %s: lee %.0f t/s, escribe %.1f t/s", "  %s: reads %.0f t/s, writes %.1f t/s"),
				strings.Join(t.Args, " "), deref(t.Read), deref(t.Write)))
		} else {
			ui.Warn(fmt.Sprintf("  %s: %s", strings.Join(t.Args, " "), derefString(t.Error)))
		}
	}
	if c.Chosen == nil {
		return nil, errors.New(text("ninguna configuración de llama-server anduvo; mirá los registros en memory/calibrate",
			"no llama-server setting worked; see the logs in memory/calibrate"))
	}
	setup := readSessionsSetup(s.env.home)
	setup.Calibration = c
	if err := writeSessionsSetup(s.env.home, setup); err != nil {
		return nil, err
	}
	ui.Info(fmt.Sprintf(text("Elegido: %s", "Chosen: %s"), strings.Join(c.Chosen, " ")))
	return c.Chosen, nil
}

// ---- ajustes ----

// SessionsDisable la apaga y quita la tarea; lo guardado queda.
func (s *ManagerService) SessionsDisable() error { return s.disableSessions() }

func (s *ManagerService) disableSessions() error {
	err := writeSessions(s.env.home, func(t map[string]any) { t["enabled"] = false })
	return errors.Join(err, s.env.schedule.remove())
}

// SessionsSetInterval cambia cada cuántos minutos corre (si está activada, reprograma).
func (s *ManagerService) SessionsSetInterval(minutes int) error {
	if !validInterval(minutes) {
		return fmt.Errorf("interval must be one of %v", sessionIntervals)
	}
	if !readSessionsConfig(s.env.home).enabled {
		setup := readSessionsSetup(s.env.home)
		setup.Interval = minutes
		return writeSessionsSetup(s.env.home, setup)
	}
	return s.setInterval(minutes)
}

func (s *ManagerService) setInterval(minutes int) error {
	setup := readSessionsSetup(s.env.home)
	setup.Interval = minutes
	if err := writeSessionsSetup(s.env.home, setup); err != nil {
		return err
	}
	// en Windows la tarea lanza la copia del manager de <home>/bin: tiene que existir
	if s.env.schedule.goos == "windows" {
		if _, err := copySelf(s.env.home, s.env.self, initialLanguage(s.env)); err != nil {
			return err
		}
	}
	return s.env.schedule.install(minutes)
}

// SessionsSetArgs personaliza los flags de `llama-server` (separados por espacios).
func (s *ManagerService) SessionsSetArgs(args string) error {
	fields := strings.Fields(args)
	return writeSessions(s.env.home, func(t map[string]any) { t["args"] = fields })
}

// SessionsResetArgs vuelve a los flags de la última calibración.
func (s *ManagerService) SessionsResetArgs() error {
	chosen := readSessionsSetup(s.env.home).Calibration.Chosen
	if chosen == nil {
		return errors.New("there is no calibration yet")
	}
	return writeSessions(s.env.home, func(t map[string]any) { t["args"] = chosen })
}

// SessionsSetServer cambia el `llama-server` (otra build o uno propio).
func (s *ManagerService) SessionsSetServer(path string) error {
	if !fileExists(path) {
		return fmt.Errorf("%s does not exist", path)
	}
	return writeSessions(s.env.home, func(t map[string]any) { t["server"] = path })
}

// SessionsSetBudget cambia el tope de la memoria de sesiones.
func (s *ManagerService) SessionsSetBudget(mb int) error {
	if mb < sessionsMinMB || mb > sessionsMaxMB {
		return fmt.Errorf("budget_mb must be between %d and %d", sessionsMinMB, sessionsMaxMB)
	}
	return writeSessions(s.env.home, func(t map[string]any) { t["budget_mb"] = mb })
}

// SessionsSetWhileAway activa o apaga que la corrida siga con más tandas mientras la PC está
// inactiva y enchufada (`sessions::pace` en el núcleo).
func (s *ManagerService) SessionsSetWhileAway(on bool) error {
	return writeSessions(s.env.home, func(t map[string]any) { t["while_away"] = on })
}

// ---- corridas y datos ----

// SessionsRunNow lanza una corrida desprendida y vuelve enseguida.
func (s *ManagerService) SessionsRunNow() error {
	return s.env.memory.start(s.env.home, "memory", "sessions")
}

// SessionsCancel termina la corrida en curso: lo guardado por bloque queda completo.
func (s *ManagerService) SessionsCancel() error {
	status, err := s.SessionsStatus()
	if err != nil || status.Running == nil {
		return err
	}
	return s.env.memory.kill(int(*status.Running))
}

// SessionsTopicInfo es un tema en la lista (store.rs TopicInfo).
type SessionsTopicInfo struct {
	ID      int64    `json:"id"`
	Title   string   `json:"title"`
	Tags    []string `json:"tags"`
	Notes   int64    `json:"notes"`
	Updated string   `json:"updated"`
}

type SessionsListing struct {
	Total  int64               `json:"total"`
	Topics []SessionsTopicInfo `json:"topics"`
}

// SessionsTopicView es un tema con sus notas (topics.rs TopicView).
type SessionsTopicView struct {
	ID    int64          `json:"id"`
	Title string         `json:"title"`
	Tags  []string       `json:"tags"`
	Notes []SessionsNote `json:"notes"`
}

type SessionsNote struct {
	ID         int64          `json:"id"`
	At         string         `json:"at"`
	Agent      string         `json:"agent"`
	Session    string         `json:"session"`
	Unverified []string       `json:"unverified"`
	Lines      []SessionsLine `json:"lines"`
}

type SessionsLine struct {
	ID       int64  `json:"id"`
	Text     string `json:"text"`
	Replaced bool   `json:"replaced"`
}

// SessionsLineEdit es el texto nuevo de una línea vigente; vacío la borra (edit.rs LineEdit).
type SessionsLineEdit struct {
	ID   int64  `json:"id"`
	Text string `json:"text"`
}

func (s *ManagerService) SessionsList(project, filter string, offset, limit int) (SessionsListing, error) {
	var listing SessionsListing
	err := s.memoryJSON(&listing, "sessions-list", "--project", project, "--filter", filter,
		"--offset", fmt.Sprint(offset), "--limit", fmt.Sprint(limit))
	return listing, err
}

func (s *ManagerService) SessionsTopic(id int64) (*SessionsTopicView, error) {
	var view *SessionsTopicView
	err := s.memoryJSON(&view, "sessions-topic", "--id", fmt.Sprint(id))
	return view, err
}

// SessionsForget borra una nota, un tema, un proyecto o todo (kind: note, topic, project, all).
func (s *ManagerService) SessionsForget(kind, value string) error {
	switch kind {
	case "all":
		return s.memoryJSON(nil, "sessions-forget", "--all")
	case "note", "topic", "project":
		return s.memoryJSON(nil, "sessions-forget", "--"+kind, value)
	}
	return fmt.Errorf("unknown kind %q", kind)
}

// SessionsRenameTopic corrige el título de un tema. Las reglas (vacío, largo) son del núcleo.
// El título va pegado a su opción: uno que empieza con «-» no se confunde con otra opción.
func (s *ManagerService) SessionsRenameTopic(topic int64, title string) error {
	return s.sessionsEdit("--topic", fmt.Sprint(topic), "--title="+title)
}

// SessionsEditNote corrige las líneas vigentes de una nota y el núcleo recalcula sus vectores.
func (s *ManagerService) SessionsEditNote(note int64, lines []SessionsLineEdit) error {
	data, err := json.Marshal(lines)
	if err != nil {
		return err
	}
	return s.sessionsEdit("--note", fmt.Sprint(note), "--lines", string(data))
}

// sessionsEdit corre la corrección y avisa si el tema o la nota ya no existen (otra ventana o
// una corrida los borró entre la vista y el guardado): sin esto la ventana diría «guardado».
func (s *ManagerService) sessionsEdit(args ...string) error {
	var reply struct {
		Edited bool `json:"edited"`
	}
	if err := s.memoryJSON(&reply, append([]string{"sessions-edit"}, args...)...); err != nil {
		return err
	}
	if !reply.Edited {
		return errors.New(initialLanguage(s.env).text("el tema o la nota ya no existe", "the topic or note no longer exists"))
	}
	return nil
}

func (s *ManagerService) SessionsExclude(project string, excluded bool) error {
	args := []string{"sessions-exclude", "--project", project}
	if !excluded {
		args = append(args, "--undo")
	}
	return s.memoryJSON(nil, args...)
}

// ---- archivos ----

func validInterval(minutes int) bool {
	for _, m := range sessionIntervals {
		if m == minutes {
			return true
		}
	}
	return false
}

func sessionsSetupPath(home string) string {
	return filepath.Join(home, filepath.FromSlash(sessionsSetupRel))
}

func readSessionsSetup(home string) sessionsSetup {
	setup := sessionsSetup{Interval: defaultInterval}
	data, err := os.ReadFile(sessionsSetupPath(home))
	if err == nil {
		_ = json.Unmarshal(data, &setup)
	}
	if !validInterval(setup.Interval) {
		setup.Interval = defaultInterval
	}
	return setup
}

func writeSessionsSetup(home string, setup sessionsSetup) error {
	data, err := json.MarshalIndent(setup, "", "  ")
	if err != nil {
		return err
	}
	return writeFile(sessionsSetupPath(home), append(data, '\n'))
}

// writeSessions cambia [sessions] de unicorn.toml, con rutas absolutas.
func writeSessions(home string, change func(t map[string]any)) error {
	return updateUnicornConfig(home, func(cfg map[string]any) { change(section(cfg, "sessions")) })
}

type sessionsConfig struct {
	enabled       bool
	server, model string
}

func readSessionsConfig(home string) sessionsConfig {
	cfg, err := readTOML(unicornConfigPath(home))
	if err != nil {
		return sessionsConfig{}
	}
	t, _ := cfg["sessions"].(map[string]any)
	enabled, _ := t["enabled"].(bool)
	server, _ := t["server"].(string)
	model, _ := t["model"].(string)
	return sessionsConfig{enabled: enabled, server: server, model: model}
}

// runSessionsOnce es lo que hace el Manager con --sessions (la tarea programada de Windows):
// una corrida sin ventana, y termina.
func runSessionsOnce(home string) {
	cmd := exec.Command(unicornBin(home), "memory", "sessions")
	hideWindow(cmd)
	_ = cmd.Run()
}

func boolRank(b bool) int {
	if b {
		return 1
	}
	return 0
}

func deref(f *float64) float64 {
	if f == nil {
		return 0
	}
	return *f
}

func derefString(s *string) string {
	if s == nil {
		return ""
	}
	return *s
}
