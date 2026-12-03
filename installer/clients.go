package main

import (
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"strings"
)

// Client describe un agente de IA al que se le instala la skill y, si lo soporta, el hook.
// UserSkills vacío significa que el cliente no tiene una carpeta de skills de usuario
// confirmada. Los hooks de cada cliente están en hookSpecs.
type Client struct {
	Name       string
	UserSkills string // carpeta de skills relativa al home del usuario

	// ConfigEnv es la variable de entorno documentada que mueve la carpeta de
	// configuración de usuario del cliente (vacía si no hay una). Con la
	// variable definida, las rutas de usuario bajo ConfigDir pasan a
	// <variable>/<EnvSubdir>/<resto>. Claude Code se resuelve por perfiles.
	ConfigEnv string
	ConfigDir string // carpeta de configuración relativa al home (".codex")
	EnvSubdir string // carpeta que el cliente crea dentro de la variable
}

const (
	claudeCodeName    = "Claude Code"
	codexName         = "Codex"
	defaultClientName = claudeCodeName
)

// clients replica la lista de ../liteSpec/profiles.go. Fuentes de las
// carpetas de usuario (documentación oficial, 2026-11-28) en 03-skill.md;
// Devin Local, ADE, Zed y MiniMax Code no tienen una confirmada. Las variables
// de directorio (ConfigEnv) y sus fuentes están en 06-perfiles-registro-desinstalar.md.
var clients = []Client{
	{Name: codexName, UserSkills: ".agents/skills"}, // CODEX_HOME: codexProfiles
	{Name: claudeCodeName, UserSkills: ".claude/skills"},
	{Name: "GitHub Copilot", UserSkills: ".copilot/skills", ConfigEnv: "COPILOT_HOME", ConfigDir: ".copilot"},
	{Name: "Cursor", UserSkills: ".cursor/skills"},
	{Name: "OpenCode", UserSkills: ".config/opencode/skills"},
	{Name: "Qoder CLI", UserSkills: ".qoder/skills"},
	{Name: "Gemini CLI", UserSkills: ".gemini/skills", ConfigEnv: "GEMINI_CLI_HOME", ConfigDir: ".gemini", EnvSubdir: ".gemini"},
	{Name: "Antigravity", UserSkills: ".gemini/config/skills"},
	{Name: "Qwen Code", UserSkills: ".qwen/skills", ConfigEnv: "QWEN_HOME", ConfigDir: ".qwen"},
	{Name: "Cline", UserSkills: ".cline/skills"},
	{Name: "Devin Local"},
	{Name: "ADE"},
	{Name: "Zed"},
	{Name: "MiniMax Code"},
}

func clientNames() []string {
	names := make([]string, len(clients))
	for i, client := range clients {
		names[i] = client.Name
	}
	return names
}

// parseClients resuelve una lista separada por comas de nombres de cliente,
// sin distinguir mayúsculas y sin repetir.
func parseClients(value string) ([]Client, error) {
	var selected []Client
	seen := map[string]bool{}
	for name := range strings.SplitSeq(value, ",") {
		name = strings.TrimSpace(name)
		index := indexOfClient(name)
		if index < 0 {
			return nil, fmt.Errorf("cliente desconocido %q (opciones: %s)", name, strings.Join(clientNames(), ", "))
		}
		if !seen[clients[index].Name] {
			seen[clients[index].Name] = true
			selected = append(selected, clients[index])
		}
	}
	return selected, nil
}

func indexOfClient(name string) int {
	for i, client := range clients {
		if strings.EqualFold(client.Name, name) {
			return i
		}
	}
	return -1
}

// defaultClients son los clientes cuya carpeta está en el home del usuario o, si no hay
// ninguno, Claude Code.
func defaultClients(base string) []Client {
	var detected []Client
	for _, client := range clients {
		if client.UserSkills == "" {
			continue
		}
		folder, _, _ := strings.Cut(client.UserSkills, "/")
		if info, err := os.Stat(filepath.Join(base, folder)); err == nil && info.IsDir() {
			detected = append(detected, client)
		}
	}
	if len(detected) > 0 {
		return detected
	}
	return []Client{clients[indexOfClient(defaultClientName)]}
}

// userPath resuelve una ruta de usuario del cliente (relativa al home): si su
// variable de directorio está definida, la carpeta de configuración se mueve
// allí; si no, queda bajo el home.
func (env environment) userPath(client Client, rel string) string {
	if client.ConfigEnv != "" {
		if base := env.getenv(client.ConfigEnv); base != "" {
			if rest, ok := strings.CutPrefix(rel, client.ConfigDir+"/"); ok {
				return filepath.Join(base, client.EnvSubdir, filepath.FromSlash(rest))
			}
		}
	}
	return filepath.Join(env.userHome, filepath.FromSlash(rel))
}

// claudeProfiles son los directorios de configuración de Claude Code del
// usuario: $CLAUDE_CONFIG_DIR (o ~/.claude) y cada carpeta ~/.claude* que
// tenga un .claude.json.
func (env environment) claudeProfiles() []string {
	primary := filepath.Join(env.userHome, ".claude")
	if dir := env.getenv("CLAUDE_CONFIG_DIR"); dir != "" {
		primary = filepath.Clean(dir)
	}
	profiles := []string{primary}
	entries, _ := os.ReadDir(env.userHome)
	for _, entry := range entries {
		dir := filepath.Join(env.userHome, entry.Name())
		if entry.IsDir() && strings.HasPrefix(entry.Name(), ".claude") && !slices.Contains(profiles, dir) &&
			fileExists(env.claudeJSON(dir)) {
			profiles = append(profiles, dir)
		}
	}
	return profiles
}

// codexProfiles son los directorios de configuración de Codex del usuario: $CODEX_HOME (o
// ~/.codex) y cada carpeta ~/.codex* que tenga un config.toml.
func (env environment) codexProfiles() []string {
	primary := filepath.Join(env.userHome, ".codex")
	if dir := env.getenv("CODEX_HOME"); dir != "" {
		primary = filepath.Clean(dir)
	}
	profiles := []string{primary}
	entries, _ := os.ReadDir(env.userHome)
	for _, entry := range entries {
		dir := filepath.Join(env.userHome, entry.Name())
		if entry.IsDir() && strings.HasPrefix(entry.Name(), ".codex") && !slices.Contains(profiles, dir) &&
			fileExists(filepath.Join(dir, "config.toml")) {
			profiles = append(profiles, dir)
		}
	}
	return profiles
}

// profiles son las carpetas de configuración elegidas de los clientes que tienen varias.
type profiles struct{ claude, codex []string }

func (plan Plan) profiles() profiles { return profiles{plan.ClaudeProfiles, plan.CodexProfiles} }

// allProfiles son todas las carpetas que hay en el equipo (para desinstalar).
func (env environment) allProfiles() profiles {
	return profiles{env.claudeProfiles(), env.codexProfiles()}
}

// claudeJSON es el archivo de configuración de un perfil. Para ~/.claude es
// ~/.claude.json, su ubicación documentada; para los demás, <perfil>/.claude.json.
func (env environment) claudeJSON(profile string) string {
	if profile == filepath.Join(env.userHome, ".claude") {
		return filepath.Join(env.userHome, ".claude.json")
	}
	return filepath.Join(profile, ".claude.json")
}

// userSkillRoots son las carpetas de skills de usuario del cliente; las de
// Claude Code son una por perfil.
func (env environment) userSkillRoots(client Client, chosen profiles) []string {
	if client.Name == claudeCodeName {
		roots := make([]string, len(chosen.claude))
		for i, profile := range chosen.claude {
			roots[i] = filepath.Join(profile, "skills")
		}
		return roots
	}
	if client.UserSkills == "" {
		return nil
	}
	return []string{env.userPath(client, client.UserSkills)}
}
