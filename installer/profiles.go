package main

import (
	"os"
	"path/filepath"
	"slices"
	"strings"
)

// Perfiles: Claude Code, Codex y MiniMax Code pueden tener varias carpetas de configuración
// (una por cuenta). Acá se detectan en el equipo; la ventana elige en cuáles instalar.

// chosenProfiles son las carpetas de configuración por nombre de cliente: las elegidas en la
// ventana o todas las del equipo. Solo tienen entrada los clientes con perfiles.
type chosenProfiles map[string][]string

// claudeProfiles son los directorios de configuración de Claude Code del
// usuario: $CLAUDE_CONFIG_DIR (o ~/.claude) y cada carpeta ~/.claude* que
// tenga un .claude.json.
func (env environment) claudeProfiles() []string {
	return env.profilesUnder(".claude", "CLAUDE_CONFIG_DIR", func(dir string) bool { return fileExists(env.claudeJSON(dir)) })
}

// codexProfiles son los directorios de configuración de Codex del usuario: $CODEX_HOME (o
// ~/.codex) y cada carpeta ~/.codex* que tenga un config.toml.
func (env environment) codexProfiles() []string {
	return env.profilesUnder(".codex", "CODEX_HOME", func(dir string) bool { return fileExists(filepath.Join(dir, "config.toml")) })
}

// profilesUnder es la carpeta principal (variable o ~/<name>) seguida de cada carpeta del home
// que empieza con name y que isProfile reconoce.
func (env environment) profilesUnder(name, variable string, isProfile func(dir string) bool) []string {
	primary := filepath.Join(env.userHome, name)
	if dir := env.getenv(variable); dir != "" {
		primary = filepath.Clean(dir)
	}
	found := []string{primary}
	entries, _ := os.ReadDir(env.userHome)
	for _, entry := range entries {
		dir := filepath.Join(env.userHome, entry.Name())
		if entry.IsDir() && strings.HasPrefix(entry.Name(), name) && !slices.Contains(found, dir) && isProfile(dir) {
			found = append(found, dir)
		}
	}
	return found
}

// MiniMax también usa .minimax-code para el programa. Exigimos config.yaml
// en los perfiles con sufijo para distinguirlos del directorio de instalación.
func (env environment) minimaxProfiles() []string {
	variable := "MINIMAX_DATA_DIR"
	if env.getenv(variable) == "" {
		variable = "MAVIS_DATA_DIR"
	}
	found := env.profilesUnder(".minimax", variable, func(dir string) bool {
		name := filepath.Base(dir)
		return (name == ".minimax" || (strings.HasPrefix(name, ".minimax-") && name != ".minimax-")) && fileExists(filepath.Join(dir, "config.yaml"))
	})
	// Si solo existen perfiles con nombre, la selección inicial no debe
	// crear además un perfil principal que la persona nunca usó.
	if len(found) > 1 && env.getenv(variable) == "" {
		if _, err := os.Stat(found[0]); os.IsNotExist(err) {
			return found[1:]
		}
	}
	return found
}

// allProfiles son todas las carpetas que hay en el equipo, de cada cliente con perfiles (para
// detectar y desinstalar).
func (env environment) allProfiles() chosenProfiles {
	all := chosenProfiles{}
	for _, client := range clients {
		if client.profiles != nil {
			all[client.Name] = client.profiles(env)
		}
	}
	return all
}

// claudeJSON es el archivo de configuración de un perfil. Para ~/.claude es
// ~/.claude.json, su ubicación documentada; para los demás, <perfil>/.claude.json.
func (env environment) claudeJSON(profile string) string {
	if profile == filepath.Join(env.userHome, ".claude") {
		return filepath.Join(env.userHome, ".claude.json")
	}
	return filepath.Join(profile, ".claude.json")
}
