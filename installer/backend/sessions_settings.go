package main

import (
	"errors"
	"fmt"
	"strings"
)

// Ajustes sueltos de [sessions]: cada uno cambia su clave y conserva las demás.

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

// SessionsSetBudget cambia el tope de la memoria de sesiones. El rango es de Rust: lo rechaza si
// no entra.
func (s *ManagerService) SessionsSetBudget(mb int) error {
	return updateChecked(s.env, "sessions", func(t map[string]any) { t["budget_mb"] = mb })
}

// SessionsSetWhileAway activa o apaga que la corrida siga con más tandas mientras la PC está
// inactiva y enchufada (`sessions::pace` en el núcleo).
func (s *ManagerService) SessionsSetWhileAway(on bool) error {
	return writeSessions(s.env.home, func(t map[string]any) { t["while_away"] = on })
}
