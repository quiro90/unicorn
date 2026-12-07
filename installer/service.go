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
	Language        string            `json:"language"`
	Clients         []string          `json:"clients"`
	ClaudeProfiles  []string          `json:"claudeProfiles"`
	CodexProfiles   []string          `json:"codexProfiles"`
	MiniMaxProfiles []string          `json:"minimaxProfiles"`
	Providers       []ProviderRequest `json:"providers"`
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

// Update usa el binario de este archivo. La apertura se puede reintentar por separado.
func (s *ManagerService) Update() ([]string, error) {
	var reset []string
	err := s.run(initialLanguage(s.env), func(ui UI) error {
		state := s.State()
		if !state.Foreign {
			return errors.New(ui.Lang().text("abrí el nuevo archivo del Manager", "open the new Manager file"))
		}
		req := appliedRequest(state)
		// En el reemplazo las claves siguen en el almacén y apis.toml se valida en su lugar.
		req.Providers = nil
		plan, err := newPlan(req, s.env, ui.Lang())
		if err != nil {
			return err
		}
		if err := installPrograms(plan, s.env, ui); err != nil {
			return err
		}
		reset, err = resetIncompatible(s.env, ui)
		if err != nil {
			return err
		}
		return configureInstall(plan, s.env, ui, false)
	})
	return reset, err
}

// OpenInstalled devuelve si lanzó otro proceso. Desde la propia copia basta abrir Resumen.
func (s *ManagerService) OpenInstalled() (bool, error) {
	if !isForeign(s.env) {
		return false, nil
	}
	path := filepath.Join(binDir(s.env.home), managerName())
	if err := s.env.launch(path); err != nil {
		return false, fmt.Errorf(initialLanguage(s.env).text("no se pudo abrir %s: %w", "could not open %s: %w"), path, err)
	}
	return true, nil
}

func (s *ManagerService) Reapply() error {
	return s.Apply(appliedRequest(s.State()))
}

func appliedRequest(state State) ApplyRequest {
	req := ApplyRequest{Language: state.Language}
	for _, c := range state.Clients {
		if c.Selected {
			req.Clients = append(req.Clients, c.Name)
		}
	}
	req.ClaudeProfiles = selectedPaths(state.ClaudeProfiles)
	req.CodexProfiles = selectedPaths(state.CodexProfiles)
	req.MiniMaxProfiles = selectedPaths(state.MiniMaxProfiles)
	for _, p := range state.Providers {
		if p.Configured {
			req.Providers = append(req.Providers, ProviderRequest{Name: p.Name, Model: p.Model, URL: p.URL})
		}
	}
	return req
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
