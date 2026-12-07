package main

import (
	"errors"
	"fmt"
	"path/filepath"
	"sync"
	"sync/atomic"
)

// ManagerService es lo que la ventana puede pedirle a Go (Wails genera sus bindings TS en
// frontend/bindings). Hace una operación a la vez y nunca devuelve una clave: de cada
// proveedor solo dice si está configurado.
type ManagerService struct {
	env  environment
	emit func(name string, data any)
	busy sync.Mutex
	// unsaved lo marca la ventana: hay cambios sin aplicar o sin guardar
	unsaved atomic.Bool
}

func newManagerService(env environment, emit func(name string, data any)) *ManagerService {
	return &ManagerService{env: env, emit: emit}
}

// ApplyRequest es lo elegido en la ventana. Una clave vacía conserva la guardada o reutiliza
// la de la otra etapa de la misma cuenta.
type ApplyRequest struct {
	Language       string            `json:"language"`
	Clients        []string          `json:"clients"`
	ClaudeProfiles []string          `json:"claudeProfiles"`
	CodexProfiles  []string          `json:"codexProfiles"`
	Providers      []ProviderRequest `json:"providers"`
}

func (s *ManagerService) State() State { return currentState(s.env) }

// Apply instala o modifica según lo elegido en la ventana.
func (s *ManagerService) Apply(req ApplyRequest) error {
	return s.run(parseLanguage(req.Language), func(ui UI) error {
		plan, err := newPlan(req, s.env, ui.Lang())
		if err != nil {
			return err
		}
		return install(plan, s.env, ui)
	})
}

// Update la llama un Manager que no es el instalado: pisa el binario y la copia del Manager con
// los suyos (Reapply, con lo ya elegido) y abre el Manager instalado; la ventana se cierra sola.
func (s *ManagerService) Update() error {
	if err := s.Reapply(); err != nil {
		return err
	}
	installed := filepath.Join(binDir(s.env.home), managerName())
	if err := s.env.launch(installed); err != nil {
		lang := initialLanguage(s.env)
		return fmt.Errorf(lang.text("se actualizó, pero no se pudo abrir %s: %w", "it was updated, but %s could not be opened: %w"), installed, err)
	}
	return nil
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
			req.Providers = append(req.Providers, ProviderRequest{Name: p.Name, Model: p.Model, URL: p.URL})
		}
	}
	return s.Apply(req)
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

// working dice si hay una operación en curso (la ventana no se cierra mientras tanto).
func (s *ManagerService) working() bool {
	if s.busy.TryLock() {
		s.busy.Unlock()
		return false
	}
	return true
}

// SetUnsaved lo llama la ventana cada vez que cambia si hay algo sin aplicar o sin guardar.
func (s *ManagerService) SetUnsaved(on bool) { s.unsaved.Store(on) }

// closing decide qué hacer cuando el sistema pide cerrar (Alt+F4, barra de tareas): con una
// operación en curso no se cierra; con cambios sin aplicar tampoco, y la ventana pregunta.
func (s *ManagerService) closing() (cancel, ask bool) {
	if s.working() {
		return true, false
	}
	if s.unsaved.Load() {
		return true, true
	}
	return false, false
}

// run hace una operación a la vez, con su registro y su progreso como eventos.
func (s *ManagerService) run(lang language, operation func(UI) error) error {
	if !s.busy.TryLock() {
		return errors.New(lang.text("hay otra operación en curso", "another operation is running"))
	}
	defer s.busy.Unlock()
	return operation(&eventUI{lang: lang, emit: s.emit})
}
