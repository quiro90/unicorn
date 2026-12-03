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
	writeText(t, path, content)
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

// otherHook es un hook ajeno que la instalación y la desinstalación deben conservar.
const otherHook = `{"hooks": {"PreToolUse": [{"matcher": "Bash", "hooks": [{"type": "command", "command": "x"}]}]}}` + "\n"

// installedEnvironment instala Claude Code (dos perfiles), Codex (con CODEX_HOME) y Cursor,
// con hooks ajenos en los archivos: 4 skills y 3 archivos de hooks.
func installedEnvironment(t *testing.T) (environment, *fakePath, string) {
	t.Helper()
	env, paths := testEnvironment(t)
	codexHome := filepath.Join(t.TempDir(), "codex")
	env = withVars(env, map[string]string{"CODEX_HOME": codexHome})

	personal := filepath.Join(env.userHome, ".claude-personal")
	touch(t, filepath.Join(personal, ".claude.json"), "{}\n")
	touch(t, filepath.Join(personal, "settings.json"), otherHook)
	touch(t, filepath.Join(codexHome, "hooks.json"), otherHook)
	touch(t, filepath.Join(env.userHome, ".cursor", "skills", "otra", "SKILL.md"), "otra skill")

	plan := Plan{
		Lang: spanish, NoPath: true,
		Clients:        []Client{clientNamed("Claude Code"), clientNamed("Codex"), clientNamed("Cursor")},
		ClaudeProfiles: env.claudeProfiles(),
		CodexProfiles:  env.codexProfiles(),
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

	for _, root := range []string{
		filepath.Join(env.userHome, ".cursor", "skills"),
		filepath.Join(env.userHome, ".claude", "skills"),
		filepath.Join(personal, "skills"),
		filepath.Join(env.userHome, ".agents", "skills"),
	} {
		if !fileExists(filepath.Join(root, "unicorn", "SKILL.md")) {
			t.Errorf("falta la skill en %s", root)
		}
	}
	for _, file := range []string{
		filepath.Join(env.userHome, ".claude", "settings.json"),
		filepath.Join(personal, "settings.json"),
		filepath.Join(codexHome, "hooks.json"),
	} {
		got := readText(t, file)
		if !strings.Contains(got, " hook pre-tool --agent ") || !strings.Contains(got, " hook session-start --agent ") {
			t.Errorf("faltan los hooks en %s:\n%s", file, got)
		}
	}
	if got := readText(t, filepath.Join(personal, "settings.json")); !strings.Contains(got, `"command": "x"`) {
		t.Errorf("se perdió el hook ajeno:\n%s", got)
	}
	entries, err := readRegistry(env.home)
	if err != nil || len(entries) != 7 {
		t.Fatalf("registro: %d entradas (%v)", len(entries), err)
	}
}
func TestRegistryUpdatesWithoutDuplicatingAndDropsOrphans(t *testing.T) {
	env, _ := testEnvironment(t)
	file := filepath.Join(t.TempDir(), "skills", "unicorn", "SKILL.md")
	touch(t, file, "skill")
	for range 2 {
		if err := recordInstallation(env, "Claude Code", kindSkill, file); err != nil {
			t.Fatal(err)
		}
	}
	entries, err := readRegistry(env.home)
	if err != nil || len(entries) != 1 || entries[0].File != file {
		t.Fatalf("registro inesperado: %+v (%v)", entries, err)
	}

	if err := os.Remove(file); err != nil {
		t.Fatal(err)
	}
	if entries, err = readRegistry(env.home); err != nil || len(entries) != 0 {
		t.Fatalf("la entrada huérfana debía descartarse: %+v (%v)", entries, err)
	}
}

func TestRegistryDropsHookFileWithoutUnicorn(t *testing.T) {
	env, _ := testEnvironment(t)
	file := filepath.Join(t.TempDir(), ".claude", "settings.json")
	touch(t, file, `{"hooks": {"PreToolUse": [{"hooks": [{"command": "unicorn hook pre-tool --agent claude"}]}]}}`)
	if err := recordInstallation(env, "Claude Code", kindHook, file); err != nil {
		t.Fatal(err)
	}
	if entries, err := readRegistry(env.home); err != nil || len(entries) != 1 {
		t.Fatalf("se esperaba la entrada: %+v (%v)", entries, err)
	}
	touch(t, file, otherHook)
	if entries, err := readRegistry(env.home); err != nil || len(entries) != 0 {
		t.Fatalf("se esperaba un registro vacío: %+v (%v)", entries, err)
	}
}
func TestDetectFindsGlobalSkillAndHooksWithoutRegistry(t *testing.T) {
	env, _, _ := installedEnvironment(t)
	if err := os.Remove(registryPath(env.home)); err != nil {
		t.Fatal(err)
	}
	found, err := detect(env)
	if err != nil {
		t.Fatal(err)
	}
	if len(found.items) != 7 || found.bin == "" {
		t.Fatalf("detección inesperada: %+v, bin=%q", found.items, found.bin)
	}
}

func TestUninstallRemovesOnlyUnicorn(t *testing.T) {
	env, paths, codexHome := installedEnvironment(t)
	personal := filepath.Join(env.userHome, ".claude-personal")

	if err := storeKey("UNICORN_KEY_GEMINI", "clave"); err != nil {
		t.Fatal(err)
	}
	found, err := detect(env)
	if err != nil {
		t.Fatal(err)
	}
	if len(found.items) != 8 { // 4 skills, 3 hooks y la clave
		t.Fatalf("detección inesperada: %+v", found.items)
	}

	if err := uninstall(env, &recordingUI{}, true); err != nil {
		t.Fatal(err)
	}

	for _, file := range []string{
		filepath.Join(personal, "settings.json"),
		filepath.Join(codexHome, "hooks.json"),
	} {
		got := readText(t, file)
		if strings.Contains(got, "unicorn") || !strings.Contains(got, `"command": "x"`) || strings.Contains(got, "SessionStart") {
			t.Errorf("%s quedó mal:\n%s", file, got)
		}
	}
	if got := readText(t, filepath.Join(env.userHome, ".claude", "settings.json")); strings.Contains(got, "unicorn") {
		t.Errorf("~/.claude/settings.json conserva unicorn:\n%s", got)
	}
	if !fileExists(filepath.Join(env.userHome, ".cursor", "skills", "otra", "SKILL.md")) {
		t.Error("se borró otra skill")
	}
	if keyStored("UNICORN_KEY_GEMINI") {
		t.Error("la clave debía borrarse del almacén")
	}
	for _, gone := range []string{
		filepath.Join(env.userHome, ".cursor", "skills", "unicorn"),
		filepath.Join(env.userHome, ".agents", "skills", "unicorn"),
		filepath.Join(personal, "skills", "unicorn"),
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
	if !fileExists(filepath.Join(env.userHome, ".cursor", "skills", "unicorn", "SKILL.md")) {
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

// TestWizardOffersModifyOrUninstallOnlyWhenInstalled: con una instalación previa, el asistente
// ofrece modificar o desinstalar y precarga los clientes del registro.
func TestWizardOffersModifyOrUninstallOnlyWhenInstalled(t *testing.T) {
	ask := func(env environment) (Plan, string) {
		var out strings.Builder
		// modificar (si se pregunta), Enter en clientes y perfiles, y ninguna API
		menu, _ := newTerminal(strings.NewReader("1\n\n\n\n\n\n"), &out, spanish, true)
		plan, err := buildPlan(options{lang: spanish, answers: []provider{}, search: []provider{}}, &menu, env)
		if err != nil {
			t.Fatal(err)
		}
		return plan, out.String()
	}

	empty, _ := testEnvironment(t)
	if plan, got := ask(empty); strings.Contains(got, "Desinstalar todo") || plan.Modify {
		t.Errorf("sin instalación no debe ofrecerse:\n%s", got)
	}
	installed, _, _ := installedEnvironment(t)
	plan, got := ask(installed)
	if !strings.Contains(got, "Desinstalar todo") || !plan.Modify {
		t.Errorf("falta la opción:\n%s", got)
	}
	if names := strings.Join(clientNamesOf(plan.Clients), ","); names != "Codex,Claude Code,Cursor" {
		t.Errorf("clientes precargados: %s", names)
	}
}

func clientNamesOf(list []Client) []string {
	names := make([]string, len(list))
	for i, client := range list {
		names[i] = client.Name
	}
	return names
}

// TestModifyRemovesDeselectedClients: al reinstalar sin Cursor ni un perfil de Claude, se
// quitan su skill y su hook y se conserva lo demás.
func TestModifyRemovesDeselectedClients(t *testing.T) {
	env, _, codexHome := installedEnvironment(t)
	personal := filepath.Join(env.userHome, ".claude-personal")
	plan := Plan{
		Lang: spanish, NoPath: true, Modify: true,
		Clients:        []Client{clientNamed("Claude Code"), clientNamed("Codex")},
		ClaudeProfiles: []string{filepath.Join(env.userHome, ".claude")},
		CodexProfiles:  []string{codexHome},
	}
	if err := install(plan, env, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	if fileExists(filepath.Join(env.userHome, ".cursor", "skills", "unicorn", "SKILL.md")) ||
		fileExists(filepath.Join(personal, "skills", "unicorn", "SKILL.md")) {
		t.Error("debían quitarse las skills desmarcadas")
	}
	if got := readText(t, filepath.Join(personal, "settings.json")); strings.Contains(got, "unicorn") || !strings.Contains(got, `"command": "x"`) {
		t.Errorf("el perfil desmarcado conserva unicorn o perdió lo ajeno:\n%s", got)
	}
	if !strings.Contains(readText(t, filepath.Join(codexHome, "hooks.json")), " hook pre-tool ") {
		t.Error("Codex debía conservar el hook")
	}
}

func TestCodexProfilesUseCodexHomeAndDetectedFolders(t *testing.T) {
	env, _ := testEnvironment(t)
	work := filepath.Join(env.userHome, ".codex-work")
	touch(t, filepath.Join(work, "config.toml"), "")
	touch(t, filepath.Join(env.userHome, ".codex-old", "notes.txt"), "") // sin config.toml: no es un perfil
	got := env.codexProfiles()
	if want := []string{filepath.Join(env.userHome, ".codex"), work}; strings.Join(got, "|") != strings.Join(want, "|") {
		t.Errorf("sin variable: %v", got)
	}
	home := t.TempDir()
	if got := withVars(env, map[string]string{"CODEX_HOME": home}).codexProfiles(); got[0] != home || len(got) != 2 {
		t.Errorf("con CODEX_HOME: %v", got)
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
	if got := readText(t, manager.rc); got != "alias a=b\n" {
		t.Errorf("el rc quedó %q", got)
	}
}
