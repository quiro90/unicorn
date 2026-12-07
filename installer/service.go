package main

import (
	"errors"
	"fmt"
	"path/filepath"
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

// SetPath agrega o quita <home>/bin del PATH del usuario.
func (s *ManagerService) SetPath(on bool) error {
	return s.run(initialLanguage(s.env), func(ui UI) error {
		if on {
			return addToUserPath(s.env, ui)
		}
		if _, _, err := s.env.path.Remove(binDir(s.env.home)); err != nil {
			return fmt.Errorf(ui.Lang().text("no se pudo quitar %s del PATH: %w", "could not remove %s from the PATH: %w"), binDir(s.env.home), err)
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
		return removeShortcutFile(shortcutFile(s.env), ui.Lang())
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

// run hace una operación a la vez, con su registro y su progreso como eventos.
func (s *ManagerService) run(lang language, operation func(UI) error) error {
	if !s.busy.TryLock() {
		return errors.New(lang.text("hay otra operación en curso", "another operation is running"))
	}
	defer s.busy.Unlock()
	return operation(&eventUI{lang: lang, emit: s.emit})
}
