package main

import (
	"encoding/json"
	"os"
	"path/filepath"
)

// Lo que se guarda de la memoria de sesiones: [sessions] en unicorn.toml, que lee Unicorn, y
// memory/sessions-setup.json, que es solo del Manager.

const sessionsSetupRel = "memory/sessions-setup.json"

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

// writeSessions cambia [sessions] de unicorn.toml, con rutas absolutas.
func writeSessions(home string, change func(t map[string]any)) error {
	return updateUnicornConfig(home, func(cfg map[string]any) { change(section(cfg, "sessions")) })
}

// sessionsSetup es lo que guarda el Manager aparte de unicorn.toml: el intervalo de la tarea
// y la última calibración (para «volver a lo calibrado»).
type sessionsSetup struct {
	Interval    int         `json:"interval"`
	Calibration calibration `json:"calibration"`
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
	return writeJSON(sessionsSetupPath(home), setup)
}
