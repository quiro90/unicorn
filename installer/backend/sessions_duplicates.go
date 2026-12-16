package main

import "fmt"

// Las líneas repetidas de la memoria de sesiones: buscarlas y combinar las que se eligieron. Qué
// está repetido y cómo se combina lo decide el núcleo (duplicates.rs).

// maxCombined es cuántos grupos entran en una llamada: cada huella son 16 caracteres, más el espacio
// y las comillas.
const maxCombined = maxListArgs / 20

// SessionsDuplicates es lo que encontró un análisis (duplicates.rs Analysis).
type SessionsDuplicates struct {
	Notes     int64                    `json:"notes"`
	Redundant int64                    `json:"redundant"`
	Groups    []SessionsDuplicateGroup `json:"groups"`
}

// SessionsDuplicateGroup son líneas iguales de un tema; la primera es la que queda. Kind es
// verified (del mismo tramo de conversación) o possible.
type SessionsDuplicateGroup struct {
	Fingerprint string                  `json:"fingerprint"`
	Kind        string                  `json:"kind"`
	Project     string                  `json:"project"`
	Topic       string                  `json:"topic"`
	Lines       []SessionsDuplicateLine `json:"lines"`
}

type SessionsDuplicateLine struct {
	ID      int64            `json:"id"`
	Text    string           `json:"text"`
	Origins []SessionsOrigin `json:"origins"`
}

// SessionsDuplicates busca líneas repetidas sin cambiar nada.
func (s *ManagerService) SessionsDuplicates() (SessionsDuplicates, error) {
	var found SessionsDuplicates
	err := s.memoryJSON(&found, "sessions-duplicates")
	return found, err
}

// SessionsCombine combina los grupos elegidos y devuelve cuántas líneas se quitaron.
func (s *ManagerService) SessionsCombine(fingerprints []string) (int64, error) {
	if len(fingerprints) > maxCombined {
		return 0, fmt.Errorf(initialLanguage(s.env).text(
			"son demasiados grupos para una sola vez: elegí hasta %d", "too many groups at once: choose up to %d"), maxCombined)
	}
	var reply struct {
		Removed int64 `json:"removed"`
	}
	err := s.memoryJSON(&reply, append([]string{"sessions-combine", "--groups"}, fingerprints...)...)
	return reply.Removed, err
}
