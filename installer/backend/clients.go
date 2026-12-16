package main

import (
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

	// profiles detecta las carpetas de configuración (perfiles) del cliente que se eligen en la
	// ventana: sus hooks, y la skill si profileSkills no está vacío, van a cada una. nil si el
	// cliente no tiene perfiles. Sumar uno es completar este campo en su fila.
	profiles func(env environment) []string
	// profileSkills es la carpeta de skills dentro de cada perfil.
	profileSkills string
	// hook es cómo se registra su hook; nil si solo recibe la skill.
	hook *hookSpec
	// note es lo que la persona tiene que hacer en el cliente para que el hook corra (es, en).
	note [2]string
}

const (
	claudeCodeName    = "Claude Code"
	codexName         = "Codex"
	minimaxName       = "MiniMax Code"
	defaultClientName = claudeCodeName
)

// clients son los agentes que conoce el manager, en el orden de la ventana. Las carpetas de
// usuario, las variables de directorio y los formatos de hooks salen de la documentación
// oficial de cada cliente (2026-11-28; Zed, DAEX, Pi y Devin Local, 2026-12-08; Hermes Agent,
// OpenClaw, MiniMax Code y Antigravity, 2026-12-11).
// Codex, Zed, DAEX y Pi comparten ~/.agents/skills.
var clients = []Client{
	{Name: codexName, UserSkills: ".agents/skills", profiles: environment.codexProfiles,
		hook: &hookSpec{agent: "codex", profileFile: "hooks.json",
			events: []hookEvent{preTool("PreToolUse", "Bash"), sessionStart}},
		note: [2]string{"Codex: aprueba el hook una vez con /hooks.", "Codex: approve the hook once with /hooks."}},
	{Name: claudeCodeName, UserSkills: ".claude/skills", profiles: environment.claudeProfiles, profileSkills: "skills",
		hook: &hookSpec{agent: "claude", profileFile: "settings.json",
			events: []hookEvent{preTool("PreToolUse", "Bash|PowerShell|Grep|Glob|WebSearch|WebFetch|Edit|Write|MultiEdit|NotebookEdit"), opaqueReads,
				postTool("PostToolUse", "Bash|PowerShell"), sessionStart}, quotedPath: true}},
	// Copilot CLI: solo el hook post-ejecución (reemplaza la salida con `modifiedResult`)
	{Name: "GitHub Copilot", UserSkills: ".copilot/skills", ConfigEnv: "COPILOT_HOME", ConfigDir: ".copilot",
		hook: &hookSpec{agent: "copilot", userFile: ".copilot/hooks/unicorn.json", file: ownJSON,
			events: []hookEvent{postTool("postToolUse", "bash|powershell")}},
		note: [2]string{"Copilot CLI: reinicia la CLI para que lea el hook.", "Copilot CLI: restart the CLI so it loads the hook."}},
	{Name: "Cursor", UserSkills: ".cursor/skills"},
	{Name: "OpenCode", UserSkills: ".config/opencode/skills", ConfigDir: ".config/opencode"},
	{Name: "Qoder CLI", UserSkills: ".qoder/skills",
		hook: &hookSpec{agent: "qoder", userFile: ".qoder/settings.json",
			events: []hookEvent{preTool("PreToolUse", "Bash"), sessionStart}},
		note: [2]string{"Qoder: reinicia el IDE para que lea los hooks.", "Qoder: restart the IDE so it loads the hooks."}},
	{Name: "Gemini CLI", UserSkills: ".gemini/skills", ConfigEnv: "GEMINI_CLI_HOME", ConfigDir: ".gemini", EnvSubdir: ".gemini",
		hook: &hookSpec{agent: "gemini", userFile: ".gemini/settings.json",
			events: []hookEvent{preTool("BeforeTool", "run_shell_command|grep_search|search_file_content|glob|list_directory|google_web_search|web_fetch"), sessionStart}}},
	{Name: "Antigravity", UserSkills: ".gemini/config/skills",
		hook: &hookSpec{agent: "antigravity", userFile: ".gemini/config/hooks.json", namedGroup: "unicorn",
			events: []hookEvent{preTool("PreToolUse", "run_command"), sessionStart}}},
	{Name: "Qwen Code", UserSkills: ".qwen/skills", ConfigEnv: "QWEN_HOME", ConfigDir: ".qwen",
		hook: &hookSpec{agent: "qwen", userFile: ".qwen/settings.json",
			events: []hookEvent{preTool("PreToolUse", "run_shell_command|grep_search|glob|list_directory|web_search|web_fetch"), sessionStart}}},
	{Name: "Cline", UserSkills: ".cline/skills"},
	{Name: "Devin Local", UserSkills: "devin/skills", appConfig: true,
		hook: &hookSpec{agent: "devin", userFile: "devin/config.json",
			events: []hookEvent{preTool("PreToolUse", "exec"), sessionStart}}},
	// DAEX (antes ADE) guarda sus datos en ~/.daex; Zed, su configuración en la de aplicaciones.
	{Name: "DAEX", UserSkills: ".agents/skills", detectDir: inHome(".daex")},
	{Name: "Zed", UserSkills: ".agents/skills", detectDir: func(env environment, _ Client) string { return env.appConfigPath("zed") }},
	// Pi también lee ~/.pi/agent/skills; la compartida evita una copia más. Su hook es una
	// extensión TypeScript (script.go); PI_CODING_AGENT_DIR mueve ~/.pi/agent.
	{Name: "Pi", UserSkills: ".agents/skills", detectDir: inHome(".pi/agent"),
		ConfigEnv: "PI_CODING_AGENT_DIR", ConfigDir: ".pi/agent",
		hook: &hookSpec{agent: "pi", userFile: ".pi/agent/extensions/unicorn.ts", file: ownScript, script: piScript},
		note: [2]string{"Pi: reinicia Pi o usa /reload para cargar la extensión.", "Pi: restart Pi or run /reload to load the extension."}},
	{Name: minimaxName, UserSkills: ".minimax/skills", profiles: environment.minimaxProfiles, profileSkills: "skills",
		hook: &hookSpec{agent: "minimax", profileFile: "hooks.json", requiresEnabled: true,
			events: []hookEvent{preTool("PreToolUse", "bash"), sessionStart}}},
	// Hermes: hooks de shell en el config.yaml de cada perfil (yaml.go). Su consentimiento lo da
	// la persona: el Manager no toca la lista de hooks aprobados. Sin post-tool: un hook de shell
	// no puede reemplazar la salida. La guía va por `pre_llm_call` (el hook la da en el primer turno).
	{Name: "Hermes Agent", UserSkills: ".hermes/skills", profiles: environment.hermesProfiles, profileSkills: "skills",
		hook: &hookSpec{agent: "hermes", profileFile: "config.yaml", file: mergedYAML, quotedPath: true,
			remoteTerminal: hermesRemoteTerminal,
			events: []hookEvent{preTool("pre_tool_call", "terminal|search_files|web_search|web_extract"),
				{name: "pre_llm_call", arg: "session-start"}}},
		note: [2]string{
			"Hermes: aprueba el hook la primera vez que abras `hermes chat` (en el gateway o cron queda inactivo hasta aprobarlo).",
			"Hermes: approve the hook the first time you open `hermes chat` (in the gateway or cron it stays inactive until approved)."}},
	// OpenClaw también lee ~/.agents/skills, pero la skill va en cada perfil: se elige por perfil
	// y no depende de otro cliente para detectarla o quitarla. Su hook es un plugin propio
	// (script.go, openclaw.go) que su CLI activa; la guía necesita un permiso que da la persona.
	{Name: "OpenClaw", UserSkills: ".openclaw/skills", profiles: environment.openclawProfiles, profileSkills: "skills",
		hook: &hookSpec{agent: "openclaw", profileFile: openclawPluginFile, file: ownScript, script: openclawScript,
			activate: enableOpenClawPlugin, deactivate: disableOpenClawPlugin},
		note: [2]string{
			"OpenClaw: reinicia el gateway (`openclaw gateway restart`) para cargar el plugin. Para que también dé la guía al empezar, autorízalo: `openclaw config set plugins.entries.unicorn.hooks.allowConversationAccess true` (con `--profile <nombre>` en otros perfiles).",
			"OpenClaw: restart the gateway (`openclaw gateway restart`) to load the plugin. To also add the guide at session start, allow it: `openclaw config set plugins.entries.unicorn.hooks.allowConversationAccess true` (with `--profile <name>` for other profiles)."}},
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

// userSkillRoots son las carpetas de skills de usuario del cliente: una por perfil si las
// tiene dentro del perfil, o la de UserSkills.
func (env environment) userSkillRoots(client Client, chosen chosenProfiles) []string {
	if client.profileSkills != "" {
		dirs := chosen[client.Name]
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

// clientDetected dice si el cliente está en el equipo, por la raíz efectiva cuando el cliente
// puede moverla: un cliente con perfiles, por cualquiera de ellos; uno que comparte su carpeta
// de skills, por la suya propia; los demás, por la carpeta de sus skills.
func clientDetected(env environment, client Client) bool {
	switch {
	case client.UserSkills == "":
		return false
	case client.profiles != nil:
		return slices.ContainsFunc(client.profiles(env), dirExists)
	case client.detectDir != nil:
		return dirExists(client.detectDir(env, client))
	}
	folder, _, _ := strings.Cut(client.UserSkills, "/")
	root := env.userPath(client, folder)
	if client.ConfigDir != "" {
		root = filepath.Dir(env.userPath(client, client.UserSkills))
	}
	return dirExists(root)
}
