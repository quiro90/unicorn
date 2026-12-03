package main

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// withVars reemplaza las variables de entorno del entorno de prueba.
func withVars(env environment, vars map[string]string) environment {
	env.getenv = func(name string) string { return vars[name] }
	return env
}

func touch(t *testing.T, path, content string) {
	t.Helper()
	mcpWrite(t, path, content)
}

func TestClaudeProfilesUseConfigDirAndDetectedFolders(t *testing.T) {
	env, _ := testEnvironment(t)
	personal := filepath.Join(env.userHome, ".claude-personal")
	touch(t, filepath.Join(personal, ".claude.json"), "{}")
	touch(t, filepath.Join(env.userHome, ".claude-code-router", "config.json"), "{}") // no es un perfil
	touch(t, filepath.Join(env.userHome, ".claude.json"), "{}")
	if err := os.MkdirAll(filepath.Join(env.userHome, ".claude"), 0o755); err != nil {
		t.Fatal(err)
	}

	got := env.claudeProfiles()
	if want := []string{filepath.Join(env.userHome, ".claude"), personal}; strings.Join(got, "|") != strings.Join(want, "|") {
		t.Errorf("sin variable: %v, se esperaba %v", got, want)
	}

	work := filepath.Join(t.TempDir(), "work")
	got = withVars(env, map[string]string{"CLAUDE_CONFIG_DIR": work}).claudeProfiles()
	if got[0] != work || len(got) != 3 {
		t.Errorf("con CLAUDE_CONFIG_DIR: %v", got)
	}
}

func TestUserPathFollowsDocumentedVariables(t *testing.T) {
	env, _ := testEnvironment(t)
	base := t.TempDir()
	env = withVars(env, map[string]string{"CODEX_HOME": base, "GEMINI_CLI_HOME": base})

	codex, gemini := clientNamed("Codex"), clientNamed("Gemini CLI")
	if got := env.userPath(codex, ".codex/config.toml"); got != filepath.Join(base, "config.toml") {
		t.Errorf("config de Codex: %s", got)
	}
	if got := env.userPath(codex, codex.UserSkills); got != filepath.Join(env.userHome, ".agents", "skills") {
		t.Errorf("la skill de Codex no se mueve con CODEX_HOME: %s", got)
	}
	if got := env.userPath(gemini, ".gemini/settings.json"); got != filepath.Join(base, ".gemini", "settings.json") {
		t.Errorf("config de Gemini CLI: %s", got)
	}
	if got := env.userPath(clientNamed("Cursor"), ".cursor/mcp.json"); got != filepath.Join(env.userHome, ".cursor", "mcp.json") {
		t.Errorf("Cursor no tiene variable: %s", got)
	}
}

// installedEnvironment instala la skill y el MCP de usuario de Claude Code (dos
// perfiles) y de Codex (con CODEX_HOME), con entradas ajenas en los archivos.
func installedEnvironment(t *testing.T) (environment, *fakePath, string) {
	t.Helper()
	env, paths := testEnvironment(t)
	codexHome := filepath.Join(t.TempDir(), "codex")
	env = withVars(env, map[string]string{"CODEX_HOME": codexHome})

	personal := filepath.Join(env.userHome, ".claude-personal")
	touch(t, filepath.Join(personal, ".claude.json"), "{\"mcpServers\": {\"otro\": {\"command\": \"x\"}}}\n")
	touch(t, filepath.Join(codexHome, "config.toml"), "[mcp_servers.otro]\ncommand = \"x\"\n")
	touch(t, filepath.Join(personal, "skills", "otra", "SKILL.md"), "otra skill")

	plan := Plan{
		Lang: spanish, Scope: scopeUser, Skill: true, MCP: true, Engine: engineNone, NoPath: true,
		Clients:        []Client{clientNamed("Claude Code"), clientNamed("Codex")},
		ClaudeProfiles: env.claudeProfiles(),
	}
	if err := install(plan, env, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	if _, _, err := paths.Add(binDir(env.home)); err != nil {
		t.Fatal(err)
	}
	return env, paths, codexHome
}

func TestInstallWritesEveryProfileAndRegistry(t *testing.T) {
	env, _, codexHome := installedEnvironment(t)
	personal := filepath.Join(env.userHome, ".claude-personal")

	for _, file := range []string{
		filepath.Join(env.userHome, ".claude", "skills", "unicorn", "SKILL.md"),
		filepath.Join(personal, "skills", "unicorn", "SKILL.md"),
		filepath.Join(env.userHome, ".agents", "skills", "unicorn", "SKILL.md"),
	} {
		if !fileExists(file) {
			t.Errorf("falta %s", file)
		}
	}
	if !strings.Contains(mcpRead(t, filepath.Join(env.userHome, ".claude.json")), `"unicorn"`) {
		t.Error("falta la entrada en ~/.claude.json")
	}
	if !strings.Contains(mcpRead(t, filepath.Join(personal, ".claude.json")), `"unicorn"`) {
		t.Error("falta la entrada en el perfil personal")
	}
	if !strings.Contains(mcpRead(t, filepath.Join(codexHome, "config.toml")), "[mcp_servers.unicorn]") {
		t.Error("falta la entrada en CODEX_HOME")
	}
	entries, err := readRegistry(env.home)
	if err != nil || len(entries) != 6 { // sin Brave, unicorn.toml (solo el idioma) no va al registro
		t.Fatalf("registro: %d entradas (%v)", len(entries), err)
	}
}

func TestRegistryUpdatesWithoutDuplicatingAndDropsOrphans(t *testing.T) {
	env, _ := testEnvironment(t)
	file := filepath.Join(t.TempDir(), "skills", "unicorn", "SKILL.md")
	touch(t, file, "skill")
	plan := Plan{Scope: scopeUser}

	for range 2 {
		if err := recordInstallation(env, plan, "Claude Code", kindSkill, file); err != nil {
			t.Fatal(err)
		}
	}
	entries, err := readRegistry(env.home)
	if err != nil || len(entries) != 1 || entries[0].File != file || entries[0].Root != env.userHome {
		t.Fatalf("registro inesperado: %+v (%v)", entries, err)
	}

	if err := os.Remove(file); err != nil {
		t.Fatal(err)
	}
	if entries, err = readRegistry(env.home); err != nil || len(entries) != 0 {
		t.Fatalf("la entrada huérfana debía descartarse: %+v (%v)", entries, err)
	}
}

func TestRegistryDropsMCPFileWithoutUnicorn(t *testing.T) {
	env, _ := testEnvironment(t)
	file := filepath.Join(t.TempDir(), ".mcp.json")
	touch(t, file, `{"mcpServers": {"unicorn": {}}}`)
	if err := recordInstallation(env, Plan{Scope: scopeProject, Project: "p"}, "Claude Code", kindMCP, file); err != nil {
		t.Fatal(err)
	}
	touch(t, file, `{"mcpServers": {"otro": {}}}`)
	if entries, err := readRegistry(env.home); err != nil || len(entries) != 0 {
		t.Fatalf("se esperaba un registro vacío: %+v (%v)", entries, err)
	}
}

func TestDetectFindsGlobalSkillAndMCPWithoutRegistry(t *testing.T) {
	env, _, _ := installedEnvironment(t)
	if err := os.Remove(registryPath(env.home)); err != nil {
		t.Fatal(err)
	}
	found, err := detect(env)
	if err != nil {
		t.Fatal(err)
	}
	global, project := found.counts()
	if global != 6 || project != 0 || found.bin == "" {
		t.Fatalf("detección inesperada: %d globales, %d en proyectos, bin=%q", global, project, found.bin)
	}
}

func TestUninstallRemovesOnlyUnicorn(t *testing.T) {
	env, paths, codexHome := installedEnvironment(t)
	personal := filepath.Join(env.userHome, ".claude-personal")

	project := t.TempDir()
	touch(t, filepath.Join(project, ".mcp.json"), "{\"mcpServers\": {\"otro\": {\"command\": \"x\"}}}\n")
	touch(t, filepath.Join(project, ".unicorn", "index.db"), "índice")
	plan := Plan{Lang: spanish, Scope: scopeProject, Project: project, MCP: true, Clients: []Client{clientNamed("Claude Code")}}
	if err := install(plan, env, &recordingUI{}); err != nil {
		t.Fatal(err)
	}

	found, err := detect(env)
	if err != nil {
		t.Fatal(err)
	}
	if global, inProjects := found.counts(); global != 6 || inProjects != 1 {
		t.Fatalf("detección inesperada: %d globales, %d en proyectos", global, inProjects)
	}

	if err := uninstall(env, &recordingUI{}, true); err != nil {
		t.Fatal(err)
	}

	for _, file := range []string{filepath.Join(project, ".mcp.json"), filepath.Join(personal, ".claude.json")} {
		got := mcpRead(t, file)
		if strings.Contains(got, "unicorn") || !strings.Contains(got, `"otro": {"command": "x"}`) {
			t.Errorf("%s quedó mal:\n%s", file, got)
		}
	}
	if got := mcpRead(t, filepath.Join(codexHome, "config.toml")); strings.Contains(got, "unicorn") || !strings.Contains(got, "[mcp_servers.otro]\ncommand = \"x\"\n") {
		t.Errorf("config.toml de Codex quedó mal:\n%s", got)
	}
	if got := mcpRead(t, filepath.Join(env.userHome, ".claude.json")); strings.Contains(got, "unicorn") {
		t.Errorf("~/.claude.json conserva unicorn:\n%s", got)
	}
	if !fileExists(filepath.Join(personal, "skills", "otra", "SKILL.md")) {
		t.Error("se borró otra skill")
	}
	for _, gone := range []string{
		filepath.Join(personal, "skills", "unicorn"),
		filepath.Join(env.userHome, ".claude", "skills", "unicorn"),
		filepath.Join(env.userHome, ".agents", "skills", "unicorn"),
		filepath.Join(project, ".unicorn"),
		env.home,
	} {
		if _, err := os.Stat(gone); !os.IsNotExist(err) {
			t.Errorf("debía borrarse %s (%v)", gone, err)
		}
	}
	if len(paths.dirs) != 0 {
		t.Errorf("el PATH conserva la entrada: %v", paths.dirs)
	}
}

func TestUninstallAskedWithoutYesDefaultsToNo(t *testing.T) {
	env, _, _ := installedEnvironment(t)
	ui := &denyingUI{}
	if err := uninstall(env, ui, false); err == nil {
		t.Fatal("se esperaba que cancelara")
	}
	if !fileExists(filepath.Join(env.userHome, ".claude", "skills", "unicorn", "SKILL.md")) {
		t.Error("no debía borrar nada sin confirmación")
	}
	if ui.def {
		t.Error("la confirmación debe tener 'no' por defecto")
	}
}

// denyingUI responde "no" a toda confirmación y guarda el valor por defecto.
type denyingUI struct {
	recordingUI
	def bool
}

func (ui *denyingUI) Confirm(_ string, def bool) (bool, error) { ui.def = def; return false, nil }

func TestScopeStepOffersUninstallOnlyWithDetections(t *testing.T) {
	ask := func(env environment) string {
		var out strings.Builder
		menu, _ := newTerminal(strings.NewReader("1\n\n\n"), &out, spanish, true) // alcance y, con Enter, "no" a Brave y a AGENTS.md
		opts := options{lang: spanish, project: t.TempDir(), skill: true, componentsSet: true, engine: engineNone, clients: []Client{clientNamed("Zed")}}
		if _, err := buildPlan(opts, &menu, env); err != nil {
			t.Fatal(err)
		}
		return out.String()
	}

	empty, _ := testEnvironment(t)
	if got := ask(empty); strings.Contains(got, "Desinstalar todo") {
		t.Errorf("sin detecciones no debe ofrecerse:\n%s", got)
	}
	installed, _, _ := installedEnvironment(t)
	if got := ask(installed); !strings.Contains(got, "Desinstalar todo (6 globales, 0 en proyectos)") {
		t.Errorf("falta la opción:\n%s", got)
	}
}

func TestUninstallFlagSkipsTheWizard(t *testing.T) {
	env, paths, _ := installedEnvironment(t)
	var out strings.Builder
	if err := run([]string{"--uninstall", "--yes", "--plain", "--lang", "es"}, strings.NewReader(""), &out, env); err != nil {
		t.Fatal(err)
	}
	if _, err := os.Stat(env.home); !os.IsNotExist(err) || len(paths.dirs) != 0 {
		t.Errorf("no se desinstaló: %v, %v", err, paths.dirs)
	}
}

func TestRemoveJSONPositions(t *testing.T) {
	root := []string{"mcpServers"}
	cases := []struct{ name, in, want string }{
		{"único", "{\n  \"mcpServers\": {\n    \"unicorn\": {\"a\": 1}\n  }\n}\n", "{\n  \"mcpServers\": {}\n}\n"},
		{"primero", "{\"mcpServers\": {\"unicorn\": {}, \"otro\": {}}}", "{\"mcpServers\": {\"otro\": {}}}"},
		{"último", "{\"mcpServers\": {\"otro\": {},  \"unicorn\": {}}, \"x\": 1}", "{\"mcpServers\": {\"otro\": {}}, \"x\": 1}"},
		{"medio", "{\n\t\"mcpServers\": {\n\t\t\"a\": 1,\n\t\t\"unicorn\": {},\n\t\t\"b\": 2\n\t}\n}", "{\n\t\"mcpServers\": {\n\t\t\"a\": 1,\n\t\t\"b\": 2\n\t}\n}"},
		{"ausente", "{\"mcpServers\": {\"otro\": {}}}", "{\"mcpServers\": {\"otro\": {}}}"},
		{"sin servidores", "{\"x\": 1}", "{\"x\": 1}"},
	}
	for _, tc := range cases {
		got, err := removeJSON([]byte(tc.in), root)
		if err != nil || string(got) != tc.want {
			t.Errorf("%s: got %q (%v), want %q", tc.name, got, err, tc.want)
		}
	}
}

func TestRemoveFromPathList(t *testing.T) {
	got, changed := removeFromPathList(`C:\a;C:\Users\ana\.unicorn\bin;C:\b`, `c:\users\ana\.unicorn\bin`, ";", true)
	if !changed || got != `C:\a;C:\b` {
		t.Errorf("got %q, %v", got, changed)
	}
	if _, changed := removeFromPathList("/a:/b", "/c", ":", false); changed {
		t.Error("no debía cambiar")
	}
}

func TestRCPathManagerRemove(t *testing.T) {
	userHome := t.TempDir()
	manager := newRCPathManager(userHome, "/bin/bash")
	touch(t, manager.rc, "alias a=b\n")
	if _, _, err := manager.Add("/h/.unicorn/bin"); err != nil {
		t.Fatal(err)
	}
	if _, changed, err := manager.Remove("/h/.unicorn/bin"); err != nil || !changed {
		t.Fatalf("changed=%v, err=%v", changed, err)
	}
	if got := mcpRead(t, manager.rc); got != "alias a=b\n" {
		t.Errorf("el rc quedó %q", got)
	}
}
