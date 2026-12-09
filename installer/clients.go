package main

import (
	"os"
	"path/filepath"
	"runtime"
	"slices"
	"strings"
)

// Client describe un agente de IA: dónde va la skill y, si lo soporta, el hook. Todo lo que el
// manager sabe de un cliente está en su fila de clients.
type Client struct {
	Name string
	// UserSkills es la carpeta de skills relativa a la raíz de usuario del cliente.
	UserSkills string
	// appConfig usa la configuración de aplicaciones del sistema como raíz de usuario.
	appConfig bool
	// detectDir es la carpeta que delata al cliente cuando la de sus skills es compartida
	// (~/.agents): sin ella, todos los que la comparten se verían instalados. Los clientes con
	// perfiles no la necesitan: se detectan por sus perfiles.
	detectDir func(env environment, client Client) string

	// ConfigEnv es la variable de entorno documentada que mueve la carpeta de
	// configuración de usuario del cliente (vacía si no hay una). Con la
	// variable definida, las rutas de usuario bajo ConfigDir pasan a
	// <variable>/<EnvSubdir>/<resto>.
	ConfigEnv string
	ConfigDir string // carpeta de configuración relativa al home (".codex")
	EnvSubdir string // carpeta que el cliente crea dentro de la variable

	// profile dice si el cliente tiene varias carpetas de configuración (perfiles) que se
	// eligen en la ventana: sus hooks, y la skill si profileSkills no está vacío, van a cada una.
	profile profileKind
	// profileSkills es la carpeta de skills dentro de cada perfil.
	profileSkills string
	// hook es cómo se registra su hook; nil si solo recibe la skill.
	hook *hookSpec
	// note es lo que la persona tiene que hacer en el cliente para que el hook corra (es, en).
	note [2]string
}

// profileKind es la familia de perfiles de un cliente.
type profileKind int

const (
	noProfiles profileKind = iota
	claudeProfile
	codexProfile
	minimaxProfile
)

const (
	claudeCodeName    = "Claude Code"
	codexName         = "Codex"
	minimaxName       = "MiniMax Code"
	defaultClientName = claudeCodeName
)

// clients son los agentes que conoce el manager, en el orden de la ventana. Las carpetas de
// usuario, las variables de directorio y los formatos de hooks salen de la documentación
// oficial de cada cliente (2026-11-28; Zed, DAEX, Pi y Devin Local, 2026-12-08).
// Codex, Zed, DAEX y Pi comparten ~/.agents/skills.
var clients = []Client{
	{Name: codexName, UserSkills: ".agents/skills", profile: codexProfile, // CODEX_HOME: codexProfiles
		hook: &hookSpec{agent: "codex", profileFile: "hooks.json", root: hooksRoot,
			events: []hookEvent{preTool("PreToolUse", "Bash"), sessionStart}},
		note: [2]string{"Codex: aprueba el hook una vez con /hooks.", "Codex: approve the hook once with /hooks."}},
	{Name: claudeCodeName, UserSkills: ".claude/skills", profile: claudeProfile, profileSkills: "skills",
		hook: &hookSpec{agent: "claude", profileFile: "settings.json", root: hooksRoot,
			events: []hookEvent{preTool("PreToolUse", "Bash|PowerShell|Grep|Glob|WebSearch|WebFetch|Edit|Write|MultiEdit|NotebookEdit"), opaqueReads,
				postTool("PostToolUse", "Bash|PowerShell"), sessionStart}}},
	// Copilot CLI: solo el hook post-ejecución (reemplaza la salida con `modifiedResult`)
	{Name: "GitHub Copilot", UserSkills: ".copilot/skills", ConfigEnv: "COPILOT_HOME", ConfigDir: ".copilot",
		hook: &hookSpec{agent: "copilot", userFile: ".copilot/hooks/unicorn.json", root: hooksRoot, file: ownJSON,
			events: []hookEvent{postTool("postToolUse", "bash|powershell")}},
		note: [2]string{"Copilot CLI: reinicia la CLI para que lea el hook.", "Copilot CLI: restart the CLI so it loads the hook."}},
	{Name: "Cursor", UserSkills: ".cursor/skills"},
	{Name: "OpenCode", UserSkills: ".config/opencode/skills", ConfigDir: ".config/opencode"},
	{Name: "Qoder CLI", UserSkills: ".qoder/skills",
		hook: &hookSpec{agent: "qoder", userFile: ".qoder/settings.json", root: hooksRoot,
			events: []hookEvent{preTool("PreToolUse", "Bash"), sessionStart}},
		note: [2]string{"Qoder: reinicia el IDE para que lea los hooks.", "Qoder: restart the IDE so it loads the hooks."}},
	{Name: "Gemini CLI", UserSkills: ".gemini/skills", ConfigEnv: "GEMINI_CLI_HOME", ConfigDir: ".gemini", EnvSubdir: ".gemini",
		hook: &hookSpec{agent: "gemini", userFile: ".gemini/settings.json", root: hooksRoot,
			events: []hookEvent{preTool("BeforeTool", "run_shell_command|grep_search|search_file_content|glob|list_directory|google_web_search|web_fetch"), sessionStart}}},
	{Name: "Antigravity", UserSkills: ".gemini/config/skills"},
	{Name: "Qwen Code", UserSkills: ".qwen/skills", ConfigEnv: "QWEN_HOME", ConfigDir: ".qwen",
		hook: &hookSpec{agent: "qwen", userFile: ".qwen/settings.json", root: hooksRoot,
			events: []hookEvent{preTool("PreToolUse", "run_shell_command|grep_search|glob|list_directory|web_search|web_fetch"), sessionStart}}},
	{Name: "Cline", UserSkills: ".cline/skills"},
	{Name: "Devin Local", UserSkills: "devin/skills", appConfig: true,
		hook: &hookSpec{agent: "devin", userFile: "devin/config.json", root: hooksRoot,
			events: []hookEvent{preTool("PreToolUse", "exec"), sessionStart}}},
	// DAEX (antes ADE) guarda sus datos en ~/.daex; Zed, su configuración en la de aplicaciones.
	{Name: "DAEX", UserSkills: ".agents/skills", detectDir: inHome(".daex")},
	{Name: "Zed", UserSkills: ".agents/skills", detectDir: func(env environment, _ Client) string { return env.appConfigPath("zed") }},
	// Pi también lee ~/.pi/agent/skills; la compartida evita una copia más. Su hook es una
	// extensión TypeScript (pi.go); PI_CODING_AGENT_DIR mueve ~/.pi/agent.
	{Name: "Pi", UserSkills: ".agents/skills", detectDir: inHome(".pi/agent"),
		ConfigEnv: "PI_CODING_AGENT_DIR", ConfigDir: ".pi/agent",
		hook: &hookSpec{agent: "pi", userFile: ".pi/agent/extensions/unicorn.ts", file: tsExtension},
		note: [2]string{"Pi: reinicia Pi o usa /reload para cargar la extensión.", "Pi: restart Pi or run /reload to load the extension."}},
	{Name: minimaxName, UserSkills: ".minimax/skills", profile: minimaxProfile, profileSkills: "skills"},
}

// inHome es una carpeta de detección relativa al home; la variable del cliente la mueve como a
// sus demás rutas de usuario.
func inHome(rel string) func(env environment, client Client) string {
	return func(env environment, client Client) string { return env.userPath(client, rel) }
}

func indexOfClient(name string) int {
	for i, client := range clients {
		if strings.EqualFold(client.Name, name) {
			return i
		}
	}
	return -1
}

// lookupClient es el cliente de la tabla con ese nombre (los registros guardan el nombre).
func lookupClient(name string) (Client, bool) {
	if i := indexOfClient(name); i >= 0 {
		return clients[i], true
	}
	return Client{}, false
}

// hasHook dice si el cliente recibe hook (además de la skill).
func hasHook(client Client) bool { return client.hook != nil }

// hookNote es el aviso del hook en el idioma pedido ("" si no hace falta nada).
func (client Client) hookNote(lang language) string { return lang.text(client.note[0], client.note[1]) }

// defaultClients son los clientes cuya carpeta está en el home del usuario o, si no hay
// ninguno, Claude Code.
func defaultClients(env environment) []Client {
	var detected []Client
	for _, client := range clients {
		if clientDetected(env, client) {
			detected = append(detected, client)
		}
	}
	if len(detected) > 0 {
		return detected
	}
	return []Client{clients[indexOfClient(defaultClientName)]}
}

// userPath resuelve las rutas desde la configuración de aplicaciones o desde el home,
// con la variable de directorio del cliente cuando corresponde.
func (env environment) userPath(client Client, rel string) string {
	if client.appConfig {
		return env.appConfigPath(rel)
	}
	if client.ConfigEnv != "" {
		if base := env.getenv(client.ConfigEnv); base != "" {
			// la carpeta de configuración misma o algo adentro
			if rest, ok := strings.CutPrefix(rel+"/", client.ConfigDir+"/"); ok {
				return filepath.Join(base, client.EnvSubdir, filepath.FromSlash(strings.TrimSuffix(rest, "/")))
			}
		}
	}
	return filepath.Join(env.userHome, filepath.FromSlash(rel))
}

// appConfigPath resuelve rutas de configuración de aplicación: bajo %APPDATA% en Windows y
// bajo ~/.config en los demás sistemas.
func (env environment) appConfigPath(rel string) string {
	if appData := env.getenv("APPDATA"); runtime.GOOS == "windows" && appData != "" {
		return filepath.Join(appData, filepath.FromSlash(rel))
	}
	return filepath.Join(env.userHome, ".config", filepath.FromSlash(rel))
}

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

// allProfiles son todas las carpetas que hay en el equipo (para desinstalar).
func (env environment) allProfiles() profiles {
	return profiles{env.claudeProfiles(), env.codexProfiles(), env.minimaxProfiles()}
}

// profilesOf son las carpetas de una familia de perfiles que hay en el equipo.
func (env environment) profilesOf(kind profileKind) []string {
	switch kind {
	case claudeProfile:
		return env.claudeProfiles()
	case codexProfile:
		return env.codexProfiles()
	case minimaxProfile:
		return env.minimaxProfiles()
	}
	return nil
}

// of son los perfiles elegidos de una familia.
func (chosen profiles) of(kind profileKind) []string {
	switch kind {
	case claudeProfile:
		return chosen.claude
	case codexProfile:
		return chosen.codex
	case minimaxProfile:
		return chosen.minimax
	}
	return nil
}

// claudeJSON es el archivo de configuración de un perfil. Para ~/.claude es
// ~/.claude.json, su ubicación documentada; para los demás, <perfil>/.claude.json.
func (env environment) claudeJSON(profile string) string {
	if profile == filepath.Join(env.userHome, ".claude") {
		return filepath.Join(env.userHome, ".claude.json")
	}
	return filepath.Join(profile, ".claude.json")
}

// userSkillRoots son las carpetas de skills de usuario del cliente: una por perfil si las
// tiene dentro del perfil, o la de UserSkills.
func (env environment) userSkillRoots(client Client, chosen profiles) []string {
	if client.profileSkills != "" {
		dirs := chosen.of(client.profile)
		roots := make([]string, len(dirs))
		for i, profile := range dirs {
			roots[i] = filepath.Join(profile, client.profileSkills)
		}
		return roots
	}
	if client.UserSkills == "" {
		return nil
	}
	return []string{env.userPath(client, client.UserSkills)}
}
