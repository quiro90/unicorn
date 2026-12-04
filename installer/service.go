package main

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"sync"
)

// ManagerService es lo que la ventana puede pedirle a Go (Wails genera sus bindings TS en
// frontend/bindings). Hace una operación a la vez y nunca devuelve una clave: de cada
// proveedor solo dice si está configurado.
type ManagerService struct {
	env  environment
	emit func(name string, data any)
	busy sync.Mutex
}

func newManagerService(env environment, emit func(name string, data any)) *ManagerService {
	return &ManagerService{env: env, emit: emit}
}

// State es la foto de la instalación para la ventana.
type State struct {
	Installed      bool            `json:"installed"`
	ManagerVersion string          `json:"managerVersion"`
	Language       string          `json:"language"`
	Clients        []ClientState   `json:"clients"`
	ClaudeProfiles []ProfileState  `json:"claudeProfiles"`
	CodexProfiles  []ProfileState  `json:"codexProfiles"`
	Providers      []ProviderState `json:"providers"`
	FreeEngines    []string        `json:"freeEngines"`
	OnPath         bool            `json:"onPath"`
	Shortcut       bool            `json:"shortcut"`
	Home           string          `json:"home"`
	Config         string          `json:"config"`
	Bin            string          `json:"bin"`
	Models         string          `json:"models"`
	// ModelBytes es lo que pesan los dos modelos Blink según el catálogo.
	ModelBytes int64 `json:"modelBytes"`
}

// ClientState es un agente: Hook, si recibe hook; Skill, si tiene carpeta de skills de usuario
// documentada (si no, solo el hook o nada); Detected, si su carpeta está en el home.
type ClientState struct {
	Name     string `json:"name"`
	Hook     bool   `json:"hook"`
	Skill    bool   `json:"skill"`
	Detected bool   `json:"detected"`
	Selected bool   `json:"selected"`
}

type ProfileState struct {
	Path     string `json:"path"`
	Selected bool   `json:"selected"`
}

type ProviderState struct {
	Name       string `json:"name"`
	Label      string `json:"label"`
	Stage      string `json:"stage"` // "answer" o "search"
	URL        string `json:"url"`
	HelpES     string `json:"helpEs"`
	HelpEN     string `json:"helpEn"`
	Account    string `json:"account"`
	Configured bool   `json:"configured"`
}

// ApplyRequest es lo elegido en la ventana. Una clave vacía conserva la guardada o reutiliza
// la de la otra etapa de la misma cuenta. AddPath y Shortcut en falso no quitan nada.
type ApplyRequest struct {
	Language       string            `json:"language"`
	Clients        []string          `json:"clients"`
	ClaudeProfiles []string          `json:"claudeProfiles"`
	CodexProfiles  []string          `json:"codexProfiles"`
	Providers      []ProviderRequest `json:"providers"`
	AddPath        bool              `json:"addPath"`
	Shortcut       bool              `json:"shortcut"`
}

// LogEvent es una línea del registro de una operación (evento manager:log).
type LogEvent struct {
	Level   string `json:"level"` // "info" o "warn"
	Message string `json:"message"`
}

// ProgressEvent es el avance de una descarga (evento manager:progress).
type ProgressEvent struct {
	Label string `json:"label"`
	Done  int64  `json:"done"`
	Total int64  `json:"total"`
}

const (
	eventLog      = "manager:log"
	eventProgress = "manager:progress"
)

func (s *ManagerService) State() State {
	env := s.env
	installed := installedBefore(env)
	selected := defaultClients(env.userHome)
	if installed {
		selected = registeredClients(env)
	}
	out := State{
		Installed: installed, ManagerVersion: version, Language: string(initialLanguage(env)),
		FreeEngines: freeEngines, OnPath: onPath(env), Shortcut: hasShortcut(env),
		Home: env.home, Config: unicornConfigPath(env.home), Bin: binDir(env.home),
		Models: filepath.Join(env.home, "models"),
	}
	for _, client := range clients {
		out.Clients = append(out.Clients, ClientState{
			Name: client.Name, Hook: hasHook(client), Skill: client.UserSkills != "", Detected: clientDetected(env, client),
			Selected: slices.ContainsFunc(selected, func(c Client) bool { return c.Name == client.Name }),
		})
	}
	registered, _ := readRegistry(env.home)
	out.ClaudeProfiles = profileStates(env.claudeProfiles(), registered, installed)
	out.CodexProfiles = profileStates(env.codexProfiles(), registered, installed)
	for _, p := range providers {
		stage := "answer"
		if p.stage == stageSearch {
			stage = "search"
		}
		out.Providers = append(out.Providers, ProviderState{
			Name: p.name, Label: p.label, Stage: stage, URL: p.url, HelpES: p.helpES, HelpEN: p.helpEN,
			Account: p.account, Configured: keyStored(p.keyID),
		})
	}
	if catalog, err := loadCatalog(); err == nil {
		for _, m := range catalog {
			for _, file := range m.Files {
				out.ModelBytes += file.Size
			}
		}
	}
	return out
}

// clientDetected dice si la carpeta del cliente está en el home (como defaultClients).
func clientDetected(env environment, client Client) bool {
	if client.UserSkills == "" {
		return false
	}
	folder, _, _ := strings.Cut(client.UserSkills, "/")
	info, err := os.Stat(filepath.Join(env.userHome, folder))
	return err == nil && info.IsDir()
}

// profileStates marca los perfiles que tienen algo de unicorn según el registro; sin
// instalación, o si ninguno lo tiene, van todos marcados.
func profileStates(found []string, registered []installation, installed bool) []ProfileState {
	out := make([]ProfileState, len(found))
	any := false
	for i, profile := range found {
		used := slices.ContainsFunc(registered, func(entry installation) bool { return insideDir(entry.File, profile) })
		out[i] = ProfileState{Path: profile, Selected: used}
		any = any || used
	}
	if !installed || !any {
		for i := range out {
			out[i].Selected = true
		}
	}
	return out
}

func insideDir(file, dir string) bool {
	rel, err := filepath.Rel(dir, file)
	return err == nil && rel != "." && !strings.HasPrefix(rel, "..")
}

// Apply instala o modifica según lo elegido en la ventana.
func (s *ManagerService) Apply(req ApplyRequest) error {
	return s.run(parseLanguage(req.Language), func(ui UI) error {
		plan, err := s.plan(req, ui.Lang())
		if err != nil {
			return err
		}
		return install(plan, s.env, ui)
	})
}

// Reapply vuelve a instalar con lo que ya está configurado (binario, skill, hooks, modelos).
func (s *ManagerService) Reapply() error {
	state := s.State()
	req := ApplyRequest{Language: state.Language}
	for _, c := range state.Clients {
		if c.Selected {
			req.Clients = append(req.Clients, c.Name)
		}
	}
	req.ClaudeProfiles = selectedPaths(state.ClaudeProfiles)
	req.CodexProfiles = selectedPaths(state.CodexProfiles)
	for _, p := range state.Providers {
		if p.Configured {
			req.Providers = append(req.Providers, ProviderRequest{Name: p.Name})
		}
	}
	return s.Apply(req)
}

func selectedPaths(list []ProfileState) []string {
	var out []string
	for _, p := range list {
		if p.Selected {
			out = append(out, p.Path)
		}
	}
	return out
}

// plan valida lo pedido contra lo que hay en el equipo y arma el Plan.
func (s *ManagerService) plan(req ApplyRequest, lang language) (Plan, error) {
	plan := Plan{Lang: lang, AddPath: req.AddPath, Shortcut: req.Shortcut, Modify: installedBefore(s.env)}
	for _, name := range req.Clients {
		i := indexOfClient(name)
		if i < 0 {
			return Plan{}, fmt.Errorf("cliente desconocido %q", name)
		}
		plan.Clients = append(plan.Clients, clients[i])
	}
	has := func(name string) bool { return slices.Contains(req.Clients, name) }
	var err error
	if has(claudeCodeName) {
		if plan.ClaudeProfiles, err = knownProfiles(req.ClaudeProfiles, s.env.claudeProfiles(), lang); err != nil {
			return Plan{}, err
		}
	}
	if has(codexName) {
		if plan.CodexProfiles, err = knownProfiles(req.CodexProfiles, s.env.codexProfiles(), lang); err != nil {
			return Plan{}, err
		}
	}
	plan.Providers, err = resolveProviders(req.Providers, readKey, lang)
	return plan, err
}

// knownProfiles exige que cada perfil pedido sea uno detectado: la ventana no escribe en
// carpetas arbitrarias.
func knownProfiles(requested, found []string, lang language) ([]string, error) {
	if len(requested) == 0 {
		return nil, errors.New(lang.text("elegí al menos un perfil", "choose at least one profile"))
	}
	for _, p := range requested {
		if !slices.Contains(found, p) {
			return nil, fmt.Errorf("perfil desconocido %q", p)
		}
	}
	return requested, nil
}

// Uninstall quita todo (la ventana ya confirmó). Si corre la copia de <home>/bin, la carpeta
// se borra cuando el manager se cierra.
func (s *ManagerService) Uninstall() error {
	return s.run(initialLanguage(s.env), func(ui UI) error { return uninstall(s.env, ui) })
}

// VerifyModels comprueba el sha256 de los modelos y descarga lo que falte o no coincida.
func (s *ManagerService) VerifyModels() error {
	return s.run(initialLanguage(s.env), func(ui UI) error {
		if err := ensureLayout(s.env.home); err != nil {
			return err
		}
		if err := s.env.models(s.env.home, ui); err != nil {
			return err
		}
		ui.Info(ui.Lang().text("Modelos verificados.", "Models verified."))
		return nil
	})
}

// SetPath agrega o quita <home>/bin del PATH del usuario.
func (s *ManagerService) SetPath(on bool) error {
	return s.run(initialLanguage(s.env), func(ui UI) error {
		if on {
			return addToUserPath(s.env, ui)
		}
		if _, _, err := s.env.path.Remove(binDir(s.env.home)); err != nil {
			return fmt.Errorf("no se pudo quitar %s del PATH: %w", binDir(s.env.home), err)
		}
		return nil
	})
}

// SetShortcut crea o quita el acceso directo a la copia del manager.
func (s *ManagerService) SetShortcut(on bool) error {
	return s.run(initialLanguage(s.env), func(ui UI) error {
		if on {
			return createShortcut(s.env, filepath.Join(binDir(s.env.home), managerName()), ui)
		}
		return removeShortcutFile(shortcutFile(s.env))
	})
}

// SetLanguage guarda el idioma en unicorn.toml (si ya hay instalación; si no, va con Apply).
func (s *ManagerService) SetLanguage(lang string) error {
	if !installedBefore(s.env) {
		return nil
	}
	_, err := writeUnicornConfig(s.env.home, parseLanguage(lang))
	return err
}

func (s *ManagerService) Stats() Stats { return readStats(s.env.home) }

func (s *ManagerService) Diagnostics() Diagnostics { return diagnose(s.env) }

// run hace una operación a la vez, con su registro y su progreso como eventos.
func (s *ManagerService) run(lang language, operation func(UI) error) error {
	if !s.busy.TryLock() {
		return errors.New(lang.text("hay otra operación en curso", "another operation is running"))
	}
	defer s.busy.Unlock()
	return operation(&eventUI{lang: lang, emit: s.emit})
}

// eventUI manda el registro y el progreso a la ventana como eventos.
type eventUI struct {
	lang    language
	emit    func(name string, data any)
	percent map[string]int64
}

func (ui *eventUI) Lang() language { return ui.lang }

func (ui *eventUI) Info(message string) { ui.emit(eventLog, LogEvent{Level: "info", Message: message}) }

func (ui *eventUI) Warn(message string) { ui.emit(eventLog, LogEvent{Level: "warn", Message: message}) }

// Progress manda un evento por punto porcentual, no uno por bloque leído.
func (ui *eventUI) Progress(label string, done, total int64) {
	if total <= 0 {
		return
	}
	if ui.percent == nil {
		ui.percent = map[string]int64{}
	}
	percent := min(100, done*100/total)
	if last, ok := ui.percent[label]; ok && last == percent {
		return
	}
	ui.percent[label] = percent
	ui.emit(eventProgress, ProgressEvent{Label: label, Done: done, Total: total})
}
