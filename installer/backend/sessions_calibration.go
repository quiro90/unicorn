package main

import (
	"errors"
	"fmt"
	"slices"
	"strings"
)

// Calibración: Unicorn prueba configuraciones de llama-server con el modelo elegido; acá se informa
// cada prueba, se guarda el resultado y se estima cuánto tarda un bloque.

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
	var c calibration
	if err := cliLongJSON(s.env, &c, "memory", "sessions-calibrate", "--server", server, "--model", model); err != nil {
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
