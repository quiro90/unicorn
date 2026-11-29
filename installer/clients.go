package main

import (
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"strings"
)

// Client describe un agente de IA al que se le instala la skill y el MCP.
// UserSkills vacío significa que el cliente no tiene una carpeta de skills de
// usuario confirmada. El registro MCP de cada cliente está en mcpSpecs.
type Client struct {
	Name          string
	ProjectSkills string // carpeta de skills relativa al proyecto
	UserSkills    string // carpeta de skills relativa al home del usuario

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
	defaultClientName = claudeCodeName
)

// clients replica la lista de ../liteSpec/profiles.go. Fuentes de las
// carpetas de usuario (documentación oficial, 2026-11-28) en 03-skill.md;
// Devin Local, ADE, Zed y MiniMax Code no tienen una confirmada. Las variables
// de directorio (ConfigEnv) y sus fuentes están en 06-perfiles-registro-desinstalar.md.
var clients = []Client{
	{Name: "Codex", ProjectSkills: ".agents/skills", UserSkills: ".agents/skills", ConfigEnv: "CODEX_HOME", ConfigDir: ".codex"},
	{Name: claudeCodeName, ProjectSkills: ".claude/skills", UserSkills: ".claude/skills"},
	{Name: "GitHub Copilot", ProjectSkills: ".github/skills", UserSkills: ".copilot/skills", ConfigEnv: "COPILOT_HOME", ConfigDir: ".copilot"},
	{Name: "Cursor", ProjectSkills: ".cursor/skills", UserSkills: ".cursor/skills"},
	{Name: "OpenCode", ProjectSkills: ".opencode/skills", UserSkills: ".config/opencode/skills"},
	{Name: "Qoder CLI", ProjectSkills: ".qoder/skills", UserSkills: ".qoder/skills"},
	{Name: "Gemini CLI", ProjectSkills: ".gemini/skills", UserSkills: ".gemini/skills", ConfigEnv: "GEMINI_CLI_HOME", ConfigDir: ".gemini", EnvSubdir: ".gemini"},
	{Name: "Antigravity", ProjectSkills: ".agents/skills", UserSkills: ".gemini/config/skills"},
	{Name: "Qwen Code", ProjectSkills: ".qwen/skills", UserSkills: ".qwen/skills", ConfigEnv: "QWEN_HOME", ConfigDir: ".qwen"},
	{Name: "Cline", ProjectSkills: ".cline/skills", UserSkills: ".cline/skills"},
	{Name: "Devin Local", ProjectSkills: ".devin/skills"},
	{Name: "ADE", ProjectSkills: ".ade/skills"},
	{Name: "Zed", ProjectSkills: ".agents/skills"},
	{Name: "MiniMax Code", ProjectSkills: ".minimax/skills"},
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

// defaultClients son los clientes detectados bajo base (el proyecto o el home
// del usuario) o, si no hay ninguno, Claude Code.
func defaultClients(base string) []Client {
	var detected []Client
	for _, client := range clients {
		folder, _, _ := strings.Cut(client.ProjectSkills, "/")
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
func (env environment) userSkillRoots(client Client, profiles []string) []string {
	if client.Name == claudeCodeName {
		roots := make([]string, len(profiles))
		for i, profile := range profiles {
			roots[i] = filepath.Join(profile, "skills")
		}
		return roots
	}
	if client.UserSkills == "" {
		return nil
	}
	return []string{env.userPath(client, client.UserSkills)}
}

// userMCPFiles son los archivos MCP de usuario del cliente; los de Claude Code
// son uno por perfil.
func (env environment) userMCPFiles(client Client, spec mcpSpec, profiles []string) []string {
	if client.Name == claudeCodeName {
		files := make([]string, len(profiles))
		for i, profile := range profiles {
			files[i] = env.claudeJSON(profile)
		}
		return files
	}
	if spec.userFile == "" {
		return nil
	}
	return []string{env.userPath(client, spec.userFile)}
}
