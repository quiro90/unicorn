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
	Status  string  `json:"status"`
	Reason  *string `json:"reason"`
	Sources int     `json:"sources"`
	Blocks  int     `json:"blocks"`
	// Engines son los bloques por quien respondió: un proveedor cloud (con su nombre visible) o "local".
	Engines  map[string]int `json:"engines"`
	Notes    int            `json:"notes"`
	Failed   int            `json:"failed"`
	Pending  int            `json:"pending"`
	Cleaned  int            `json:"cleaned"`
	Started  int64          `json:"started"`
	Finished int64          `json:"finished"`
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

// Lo que lee y escribe el modelo en un bloque típico (calibrate.rs BLOCK_IN y BLOCK_OUT).
const (
	blockReadTokens  = 6000
	blockWriteTokens = 450
)

// slowBlockSeconds es desde cuánto por bloque se propone volver al modelo liviano.
const slowBlockSeconds = 300

// blockSeconds estima cuánto tarda un bloque con la configuración elegida; 0 si no se midió.
func (c calibration) blockSeconds() float64 {
	for _, t := range c.Trials {
		if t.OK && slices.Equal(t.Args, c.Chosen) && valueOr(t.Read) > 0 && valueOr(t.Write) > 0 {
			return blockReadTokens / *t.Read + blockWriteTokens / *t.Write
		}
	}
	return 0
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
	// ModelTitle es el nombre del catálogo (vacío si el modelo se puso a mano); BlockSeconds, lo que
	// tarda un bloque según la última calibración (0 si no se sabe), y LighterModel, el modelo al que
	// conviene pasar porque ese tiempo es mucho (vacío si va bien).
	ModelTitle   string  `json:"model_title"`
	BlockSeconds float64 `json:"block_seconds"`
	LighterModel string  `json:"lighter_model"`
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
	// Models son los del catálogo, del más liviano al más pesado, y Recommended, cuál conviene acá.
	Models      []PlanModel    `json:"models"`
	Recommended Recommendation `json:"recommended"`
}

type PlanBuild struct {
	Tag   string `json:"tag"`
	Name  string `json:"name"`
	Accel string `json:"accel"`
	Size  int64  `json:"size"`
}

type PlanModel struct {
	// Name lo identifica en el catálogo; Title es su nombre visible.
	Name  string `json:"name"`
	Title string `json:"title"`
	File  string `json:"file"`
	Path  string `json:"path"`
	Size  int64  `json:"size"`
	// MemoryGB es lo que ocupa en uso, aproximado.
	MemoryGB int  `json:"memory_gb"`
	Present  bool `json:"present"`
	// InUse: es el de [sessions] model.
	InUse bool `json:"in_use"`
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
	status.BlockSeconds = setup.Calibration.blockSeconds()
	if m, ok := s.env.llama.catalog.modelAt(s.env.home, valueOr(status.Model)); ok {
		status.ModelTitle = m.Title
		if light := s.env.llama.catalog.Models[0]; status.BlockSeconds > slowBlockSeconds && m.Name != light.Name {
			status.LighterModel = light.Title
		}
	}
	if status.LastRun != nil {
		labelEngines(status.LastRun.Engines)
	}
	if status.Enabled && status.Missing != nil {
		if err := disableSessions(s.env); err != nil {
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
		rank := func(s LlamaServer) int {
			if s.Own && filepath.Base(filepath.Dir(s.Path)) == b.Accel {
				return 0
			}
			return 1
		}
		slices.SortStableFunc(plan.Found, func(a, c LlamaServer) int { return rank(a) - rank(c) })
	}
	current, _ := catalog.modelAt(s.env.home, readSessionsConfig(s.env.home).model)
	for _, m := range catalog.Models {
		file := m.Files[0]
		info, err := os.Stat(m.path(s.env.home))
		plan.Models = append(plan.Models, PlanModel{Name: m.Name, Title: m.Title, File: file.Name, Path: m.path(s.env.home),
			Size: file.Size, MemoryGB: m.MemoryGB, Present: err == nil && info.Size() == file.Size, InUse: m.Name == current.Name})
	}
	if len(catalog.Models) > 0 {
		light, big := catalog.Models[0].Name, catalog.Models[len(catalog.Models)-1].Name
		accel := ""
		if plan.Build != nil {
			accel = plan.Build.Accel
		}
		plan.Recommended = recommend(light, big, accel, s.env.llama.hardware())
	}
	return plan, nil
}

// ---- activar y calibrar ----

// SessionsEnable deja todo listo: `server` es un `llama-server` elegido ("" baja la build del
// catálogo), verifica o descarga el modelo elegido, calibra, escribe [sessions] y programa la tarea.
// La ventana ya mostró los tamaños y pidió confirmación.
func (s *ManagerService) SessionsEnable(server, modelName string, interval int) error {
	if err := checkInterval(interval, initialLanguage(s.env)); err != nil {
		return err
	}
	chosenModel, err := s.catalogModel(modelName)
	if err != nil {
		return err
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
		model, chosen, err := s.prepareModel(server, chosenModel, ui)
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

// SessionsSetModel cambia el modelo con la memoria activa: lo baja y lo calibra primero, así un
// corte a mitad de camino deja funcionando el anterior, que además se conserva en disco.
func (s *ManagerService) SessionsSetModel(name string) error {
	chosenModel, err := s.catalogModel(name)
	if err != nil {
		return err
	}
	return s.run(initialLanguage(s.env), func(ui UI) error {
		cfg := readSessionsConfig(s.env.home)
		if !cfg.enabled || cfg.server == "" {
			return sessionsOffError(ui.Lang())
		}
		model, chosen, err := s.prepareModel(cfg.server, chosenModel, ui)
		if err != nil {
			return err
		}
		return writeSessions(s.env.home, func(t map[string]any) {
			t["model"] = model
			t["args"] = chosen
		})
	})
}

// sessionsOffError es el motivo de lo que no se puede hacer con la memoria de sesiones sin activar.
func sessionsOffError(lang language) error {
	return errors.New(lang.text("primero activá la memoria de sesiones", "turn session memory on first"))
}

func (s *ManagerService) catalogModel(name string) (llamaModel, error) {
	m, ok := s.env.llama.catalog.modelNamed(name)
	if !ok {
		return m, fmt.Errorf(initialLanguage(s.env).text("modelo desconocido %q", "unknown model %q"), name)
	}
	return m, nil
}

// prepareModel deja el modelo en disco, verificado, y lo calibra con server; devuelve su ruta y los
// flags elegidos. No cambia [sessions].
func (s *ManagerService) prepareModel(server string, m llamaModel, ui UI) (string, []string, error) {
	downloader := modelDownloader{host: s.env.llama.hfHost, client: s.env.llama.client}
	if err := downloader.fetchModel(m.model, s.env.home, ui); err != nil {
		return "", nil, err
	}
	path := m.path(s.env.home)
	chosen, err := s.calibrateAndSave(server, path, ui)
	return path, chosen, err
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
			return sessionsOffError(ui.Lang())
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
	out, err := s.env.cli.long(s.env.home, "memory", "sessions-calibrate", "--server", server, "--model", model)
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
				strings.Join(t.Args, " "), valueOr(t.Read), valueOr(t.Write)))
		} else {
			ui.Warn(fmt.Sprintf("  %s: %s", strings.Join(t.Args, " "), valueOr(t.Error)))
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
	if seconds := c.blockSeconds(); seconds > 0 {
		ui.Info(fmt.Sprintf(text("Cada bloque de conversación tardaría unos %.1f minutos.", "Each conversation block would take about %.1f minutes."), seconds/60))
	}
	return c.Chosen, nil
}

// valueOr es *p, o el valor cero si la calibración no lo informó (null en el JSON).
func valueOr[T any](p *T) T {
	var zero T
	if p == nil {
		return zero
	}
	return *p
}

// ---- ajustes ----

// SessionsDisable la apaga y quita la tarea; lo guardado queda.
func (s *ManagerService) SessionsDisable() error { return disableSessions(s.env) }

// disableSessions la apaga y quita la tarea. forget son claves de [sessions] que se borran
// (server, model): así no queda apuntando a algo borrado a propósito, que se mostraría como un
// faltante.
func disableSessions(env environment, forget ...string) error {
	err := writeSessions(env.home, func(t map[string]any) {
		t["enabled"] = false
		for _, key := range forget {
			delete(t, key)
		}
	})
	return errors.Join(err, env.schedule.remove())
}

// restoreSessions retoma la memoria de sesiones de una configuración conservada al instalar: si
// [sessions] está activada y están `llama-server` y el modelo, vuelve a programar la tarea con el
// intervalo guardado; si falta algo, la apaga (los datos quedan). Sin respuesta del CLI no hace
// nada: la ventana lo resuelve al abrir Memoria.
func restoreSessions(env environment, ui UI) error {
	var status SessionsStatus
	if cliJSON(env, &status, "memory", "sessions-status") != nil || !status.Enabled {
		return nil
	}
	if status.Missing != nil {
		ui.Warn(fmt.Sprintf(ui.Lang().text("La memoria de sesiones se desactivó: falta %s.", "Session memory was turned off: %s is missing."), *status.Missing))
		return disableSessions(env)
	}
	if err := env.schedule.install(readSessionsSetup(env.home).Interval); err != nil {
		return err
	}
	ui.Info(ui.Lang().text("Memoria de sesiones programada de nuevo.", "Session memory scheduled again."))
	return nil
}

// SessionsRemoveModel borra un modelo del catálogo. Si es el que está en uso, primero desactiva la
// memoria de sesiones; las notas quedan.
func (s *ManagerService) SessionsRemoveModel(name string) error {
	m, err := s.catalogModel(name)
	if err != nil {
		return err
	}
	current, _ := s.env.llama.catalog.modelAt(s.env.home, readSessionsConfig(s.env.home).model)
	if current.Name == m.Name {
		if err := disableSessions(s.env, "model"); err != nil {
			return err
		}
	}
	return os.RemoveAll(m.dir(s.env.home))
}

// SessionsSetInterval cambia cada cuántos minutos corre (si está activada, reprograma).
func (s *ManagerService) SessionsSetInterval(minutes int) error {
	if err := checkInterval(minutes, initialLanguage(s.env)); err != nil {
		return err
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
		return errors.New(initialLanguage(s.env).text("todavía no hay una calibración", "there is no calibration yet"))
	}
	return writeSessions(s.env.home, func(t map[string]any) { t["args"] = chosen })
}

// SessionsSetServer cambia el `llama-server` (otra build o uno propio).
func (s *ManagerService) SessionsSetServer(path string) error {
	if !fileExists(path) {
		return fmt.Errorf(initialLanguage(s.env).text("no existe %s", "%s does not exist"), path)
	}
	return writeSessions(s.env.home, func(t map[string]any) { t["server"] = path })
}

// SessionsSetBudget cambia el tope de la memoria de sesiones.
func (s *ManagerService) SessionsSetBudget(mb int) error {
	if mb < sessionsMinMB || mb > sessionsMaxMB {
		return fmt.Errorf(initialLanguage(s.env).text("el tope tiene que estar entre %d y %d MB", "the limit must be between %d and %d MB"),
			sessionsMinMB, sessionsMaxMB)
	}
	return writeSessions(s.env.home, func(t map[string]any) { t["budget_mb"] = mb })
}

// SessionsSetWhileAway activa o apaga que la corrida siga con más tandas mientras la PC está
// inactiva y enchufada (`sessions::pace` en el núcleo).
func (s *ManagerService) SessionsSetWhileAway(on bool) error {
	return writeSessions(s.env.home, func(t map[string]any) { t["while_away"] = on })
}

// ---- corridas ----

// SessionsRunNow lanza una corrida desprendida y vuelve enseguida.
func (s *ManagerService) SessionsRunNow() error {
	return s.env.cli.start(s.env.home, "memory", "sessions")
}

// SessionsCancel termina la corrida en curso: lo guardado por bloque queda completo.
func (s *ManagerService) SessionsCancel() error {
	status, err := s.SessionsStatus()
	if err != nil || status.Running == nil {
		return err
	}
	return s.env.cli.kill(int(*status.Running))
}

// ---- archivos ----

// checkInterval rechaza un intervalo que la tarea programada no ofrece.
func checkInterval(minutes int, lang language) error {
	if validInterval(minutes) {
		return nil
	}
	return fmt.Errorf(lang.text("el intervalo tiene que ser uno de %v minutos", "the interval must be one of %v minutes"), sessionIntervals)
}

func validInterval(minutes int) bool { return slices.Contains(sessionIntervals, minutes) }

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
	return writeJSON(sessionsSetupPath(home), setup)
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
