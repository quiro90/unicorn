package main

import (
	"io/fs"
	"strings"
)

// Restos de las versiones con memoria de sesiones, llama-server y búsqueda web: Unicorn ya no
// los usa ni los migra, y al instalar o actualizar los deja como están. Desinstalar los muestra
// aparte y los borra solo si la persona lo elige (UninstallKeep.CleanLegacy), junto con la tarea
// programada que lanzaba la memoria de sesiones (schedule.go). Las claves que esas versiones
// guardaron en el almacén seguro del sistema no se tocan: se borran desde su administrador de
// credenciales.

// isLegacy dice si una ruta relativa a <home>, en formato /, es un resto de esas versiones.
func isLegacy(rel string) bool {
	lower := strings.ToLower(rel)
	switch {
	case lower == "apis.toml", lower == "memory/llama-server.log":
		return true
	case strings.HasPrefix(lower, "memory/sessions"), strings.HasPrefix(lower, "memory/calibrate/"):
		return true
	case strings.HasPrefix(lower, "llama/"), strings.HasPrefix(lower, "models/gemma"):
		return true
	case strings.HasPrefix(lower, "tmp/sources.db"):
		return true
	}
	return false
}

// hasLegacyFiles dice si <home> tiene algún resto.
func hasLegacyFiles(home string) bool {
	found := false
	walkHomeFiles(home, func(_, rel string, _ fs.FileInfo) {
		found = found || isLegacy(rel)
	})
	return found
}
