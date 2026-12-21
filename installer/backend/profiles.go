package main

import (
	"os"
	"path/filepath"
	"slices"
	"strings"
)

// Perfiles: Claude Code, Codex, MiniMax Code, Hermes Agent y OpenClaw pueden tener varias
// carpetas de configuración (una por cuenta o agente). Acá se detectan en el equipo; la ventana
// elige en cuáles instalar.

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

// openclawProfiles son los directorios de estado de OpenClaw: $OPENCLAW_STATE_DIR (o
// ~/.openclaw) y cada ~/.openclaw-<nombre> (`openclaw --profile <nombre>`) con su openclaw.json.
// Otra carpeta ~/.openclaw* no se puede nombrar con --profile, y su CLI no la activaría.
func (env environment) openclawProfiles() []string {
	return env.profilesUnder(".openclaw", "OPENCLAW_STATE_DIR", func(dir string) bool {
		name, ok := strings.CutPrefix(filepath.Base(dir), ".openclaw-")
		return ok && name != "" && fileExists(env.openclawConfig(dir))
	})
}

// openclawConfig es el openclaw.json de un perfil. OPENCLAW_CONFIG_PATH mueve el del principal.
func (env environment) openclawConfig(profile string) string {
	if path := env.getenv("OPENCLAW_CONFIG_PATH"); path != "" && profile == env.openclawHome() {
		return filepath.Clean(path)
	}
	return filepath.Join(profile, "openclaw.json")
}

// openclawHome es la carpeta principal de OpenClaw, la de `openclaw` sin --profile.
func (env environment) openclawHome() string {
	if dir := env.getenv("OPENCLAW_STATE_DIR"); dir != "" {
		return filepath.Clean(dir)
	}
	return filepath.Join(env.userHome, ".openclaw")
}

// hermesProfiles son los directorios de Hermes Agent: $HERMES_HOME (o ~/.hermes) y cada
// <principal>/profiles/<nombre> con su config.yaml (`hermes -p <nombre>`). A diferencia de los
// demás clientes, los perfiles están dentro de la carpeta principal.
func (env environment) hermesProfiles() []string {
	primary := filepath.Join(env.userHome, ".hermes")
	if dir := env.getenv("HERMES_HOME"); dir != "" {
		primary = filepath.Clean(dir)
	}
	return append([]string{primary}, profilesInside(filepath.Join(primary, "profiles"), func(dir string) bool {
		return fileExists(filepath.Join(dir, "config.yaml"))
	})...)
}

// profilesUnder es la carpeta principal (variable o ~/<name>) seguida de cada carpeta del home
// que empieza con name y que isProfile reconoce. Una ~/<name> que no existe se omite si hay
// otros perfiles: la selección inicial no debe crear un perfil principal que la persona nunca
// usó. Sola, o nombrada por la variable, se lista igual: es donde va una instalación nueva.
func (env environment) profilesUnder(name, variable string, isProfile func(dir string) bool) []string {
	primary := filepath.Join(env.userHome, name)
	named := env.getenv(variable) != ""
	if named {
		primary = filepath.Clean(env.getenv(variable))
	}
	found := []string{primary}
	entries, _ := os.ReadDir(env.userHome)
	for _, entry := range entries {
		dir := filepath.Join(env.userHome, entry.Name())
		if entry.IsDir() && strings.HasPrefix(entry.Name(), name) && !slices.Contains(found, dir) && isProfile(dir) {
			found = append(found, dir)
		}
	}
	if len(found) > 1 && !named && !dirExists(primary) {
		return found[1:]
	}
	return found
}

// profilesInside son las carpetas de parent que isProfile reconoce.
func profilesInside(parent string, isProfile func(dir string) bool) []string {
	var found []string
	entries, _ := os.ReadDir(parent)
	for _, entry := range entries {
		if dir := filepath.Join(parent, entry.Name()); entry.IsDir() && isProfile(dir) {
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
	return env.profilesUnder(".minimax", variable, func(dir string) bool {
		name := filepath.Base(dir)
		return (name == ".minimax" || (strings.HasPrefix(name, ".minimax-") && name != ".minimax-")) && fileExists(filepath.Join(dir, "config.yaml"))
	})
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

// profileStates marca los perfiles que tienen algo de unicorn según el registro; si ninguno lo
// tiene (sin instalación, o una cortada antes de los agentes), van todos marcados.
func profileStates(found []string, registered []installation) []ProfileState {
	out := make([]ProfileState, len(found))
	anyUsed := false
	for i, profile := range found {
		used := slices.ContainsFunc(registered, func(entry installation) bool { return owningProfile(entry.File, found) == profile })
		out[i] = ProfileState{Path: profile, Selected: used}
		anyUsed = anyUsed || used
	}
	if !anyUsed {
		for i := range out {
			out[i].Selected = true
		}
	}
	return out
}

// owningProfile es el perfil de found que contiene file, el más hondo si hay anidados (los de
// Hermes están dentro de la carpeta principal); "" si ninguno.
func owningProfile(file string, found []string) string {
	owner := ""
	for _, profile := range found {
		if insideDir(file, profile) && len(profile) > len(owner) {
			owner = profile
		}
	}
	return owner
}

func selectedPaths(list []ProfileState) []string {
	var out []string
	for _, p := range list {
		if p.Selected {
			out = append(out, p.Path)
		}
	}
	return out
}
