package main

import (
	"errors"
	"fmt"
	"slices"
)

// Memoria de sesiones (unicorn-core memory/sessions): un LLM local destila los historiales de
// los agentes en notas por tema. Unicorn hace las corridas y guarda; el Manager prepara lo que
// necesitan (`llama-server`, el modelo y sus flags calibrados), escribe [sessions] en
// unicorn.toml, programa la tarea y muestra lo guardado con `unicorn memory sessions-…`.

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

// SessionsStatus es run.rs Status más lo del Manager.
type SessionsStatus struct {
	Enabled   bool              `json:"enabled"`
	Server    *string           `json:"server"`
	Model     *string           `json:"model"`
	Args      []string          `json:"args"`
	Missing   *string           `json:"missing"`
	BudgetMB  uint64            `json:"budget_mb"`
	BudgetMin uint64            `json:"budget_min"`
	BudgetMax uint64            `json:"budget_max"`
	WhileAway bool              `json:"while_away"`
	SizeBytes uint64            `json:"size_bytes"`
	Projects  []SessionsProject `json:"projects"`
	Running   *uint32           `json:"running"`
	LastRun   *SessionsRun      `json:"last_run"`
	// del Manager
	Interval   int                `json:"interval"`
	Intervals  []int              `json:"intervals"` // los que se pueden elegir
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

// SessionsStatus pide el estado al binario. Si estaba activada y falta `llama-server` o el
// modelo, la desactiva (los datos quedan) y quita la tarea.
func (s *ManagerService) SessionsStatus() (SessionsStatus, error) {
	var status SessionsStatus
	if err := s.memoryJSON(&status, "sessions-status"); err != nil {
		return status, err
	}
	setup := readSessionsSetup(s.env.home)
	status.Interval = setup.Interval
	status.Intervals = slices.Clone(sessionIntervals)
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

// sessionsOffError es el motivo de lo que no se puede hacer con la memoria de sesiones sin activar.
func sessionsOffError(lang language) error {
	return errors.New(lang.text("primero activá la memoria de sesiones", "turn session memory on first"))
}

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
