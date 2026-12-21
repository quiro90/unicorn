package main

import (
	"os"
	"path/filepath"
	"slices"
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

	// Claude Code siempre crea ~/.claude; sin ella, el perfil principal no se lista
	if err := os.MkdirAll(filepath.Join(env.userHome, ".claude"), 0o755); err != nil {
		t.Fatal(err)
	}
	personal := filepath.Join(env.userHome, ".claude-personal")
	touch(t, filepath.Join(personal, ".claude.json"), "{}\n")
	touch(t, filepath.Join(personal, "settings.json"), otherHook)
	touch(t, filepath.Join(codexHome, "hooks.json"), otherHook)
	touch(t, filepath.Join(env.userHome, ".cursor", "skills", "otra", "SKILL.md"), "otra skill")

	plan := Plan{
		Lang:      spanish,
		Clients:   []Client{clientNamed("Claude Code"), clientNamed("Codex"), clientNamed("Cursor")},
		Profiles:  env.allProfiles(),
		Shortcuts: Shortcuts{Menu: true, Desktop: true},
	}
	if _, err := install(plan, env, &recordingUI{}); err != nil {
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
	if err != nil || len(entries) != 9 { // 7 de los clientes y los 2 accesos directos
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
	if len(found) != 7 {
		t.Fatalf("detección inesperada: %+v", found)
	}
}

func TestUninstallRemovesOnlyUnicorn(t *testing.T) {
	env, paths, codexHome := installedEnvironment(t)
	personal := filepath.Join(env.userHome, ".claude-personal")

	found, err := detect(env)
	if err != nil {
		t.Fatal(err)
	}
	if len(found) != 9 { // 2 accesos directos, 4 skills y 3 hooks
		t.Fatalf("detección inesperada: %+v", found)
	}

	if err := uninstall(env, UninstallKeep{}, &recordingUI{}); err != nil {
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
	// solo tenía los hooks de unicorn: queda vacío y se borra
	if fileExists(filepath.Join(env.userHome, ".claude", "settings.json")) {
		t.Error("~/.claude/settings.json quedó vacío en vez de borrarse")
	}
	if !fileExists(filepath.Join(env.userHome, ".cursor", "skills", "otra", "SKILL.md")) {
		t.Error("se borró otra skill")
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

// TestModifyRemovesDeselectedClients: al reinstalar sin Cursor ni un perfil de Claude, se
// quitan su skill y su hook y se conserva lo demás.
func TestModifyRemovesDeselectedClients(t *testing.T) {
	env, _, codexHome := installedEnvironment(t)
	personal := filepath.Join(env.userHome, ".claude-personal")
	plan := Plan{
		Lang: spanish, Modify: true,
		Clients:  []Client{clientNamed("Claude Code"), clientNamed("Codex")},
		Profiles: chosenProfiles{claudeCodeName: {filepath.Join(env.userHome, ".claude")}, codexName: {codexHome}},
	}
	if _, err := install(plan, env, &recordingUI{}); err != nil {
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

// TestApplyRemovesUnregisteredLeftovers: una skill y un hook de unicorn que el registro no tiene
// (otra versión, un perfil detectado después) en un perfil desmarcado también se quitan, y el
// registro no conserva entradas de lo quitado.
func TestApplyRemovesUnregisteredLeftovers(t *testing.T) {
	env, _, codexHome := installedEnvironment(t)
	personal := filepath.Join(env.userHome, ".claude-personal")
	if err := saveRegistry(env.home, installRegistry{}); err != nil {
		t.Fatal(err)
	}
	plan := Plan{
		Lang: spanish, Modify: true,
		Clients:  []Client{clientNamed("Claude Code"), clientNamed("Codex")},
		Profiles: chosenProfiles{claudeCodeName: {filepath.Join(env.userHome, ".claude")}, codexName: {codexHome}},
	}
	if _, err := applySelection(plan, env, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	if fileExists(filepath.Join(personal, "skills", "unicorn", "SKILL.md")) {
		t.Error("quedó la skill del perfil desmarcado")
	}
	if got := readText(t, filepath.Join(personal, "settings.json")); strings.Contains(got, " hook ") {
		t.Errorf("quedaron hooks en el perfil desmarcado:\n%s", got)
	}
	if fileExists(filepath.Join(env.userHome, ".cursor", "skills", "unicorn", "SKILL.md")) {
		t.Error("quedó la skill de un cliente desmarcado")
	}
	if !fileExists(filepath.Join(env.userHome, ".claude", "skills", "unicorn", "SKILL.md")) {
		t.Error("se quitó la skill del perfil elegido")
	}
	reg, err := loadRegistry(env.home)
	if err != nil {
		t.Fatal(err)
	}
	for _, entry := range reg.Items {
		if strings.HasPrefix(entry.File, personal) || !entry.stillInstalled() {
			t.Errorf("el registro conserva %+v", entry)
		}
	}
}

func TestCodexProfilesUseCodexHomeAndDetectedFolders(t *testing.T) {
	env, _ := testEnvironment(t)
	work := filepath.Join(env.userHome, ".codex-work")
	touch(t, filepath.Join(work, "config.toml"), "")
	touch(t, filepath.Join(env.userHome, ".codex-old", "notes.txt"), "") // sin config.toml: no es un perfil
	// ~/.codex no existe y hay otro perfil: no se lista, para no crear uno que nadie usa
	if got := env.codexProfiles(); strings.Join(got, "|") != work {
		t.Errorf("sin variable ni ~/.codex: %v", got)
	}
	touch(t, filepath.Join(env.userHome, ".codex", "config.toml"), "")
	got := env.codexProfiles()
	if want := []string{filepath.Join(env.userHome, ".codex"), work}; strings.Join(got, "|") != strings.Join(want, "|") {
		t.Errorf("sin variable: %v", got)
	}
	// la variable nombra la principal: se lista aunque no exista, y ~/.codex pasa a ser otro perfil
	home := filepath.Join(t.TempDir(), "missing")
	if got := withVars(env, map[string]string{"CODEX_HOME": home}).codexProfiles(); got[0] != home || len(got) != 3 {
		t.Errorf("con CODEX_HOME: %v", got)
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

// TestUninstallPreviewListsWhatIsLost: la vista previa trae lo de cada agente, la exploración en
// curso y los datos de <home> agrupados con su tamaño, con los restos de versiones anteriores
// aparte, antes de borrar nada.
func TestUninstallPreviewListsWhatIsLost(t *testing.T) {
	env, _, _ := installedEnvironment(t)
	writeText(t, filepath.Join(env.home, "memory", "sessions.db"), "notas")
	writeText(t, filepath.Join(env.home, "memory", "relations.db"), "relaciones")
	writeText(t, filepath.Join(env.home, "llama", "cpu", "llama-server"), "servidor")
	env.cli.run = func(_ string, args ...string) ([]byte, error) {
		return []byte(`{"running": 42}`), nil
	}

	preview, err := previewUninstall(env)
	if err != nil {
		t.Fatal(err)
	}
	if len(preview.Items) != 9 || preview.Home != env.home || preview.LegacyTask {
		t.Fatalf("vista previa incompleta: %+v", preview)
	}
	sizes := map[string]int64{}
	for _, group := range preview.Data {
		sizes[group.Name] = group.Bytes
	}
	if sizes[groupMemory] != 10 || sizes[groupLegacy] != 13 || sizes[groupConfig] == 0 || sizes[groupAlways] == 0 {
		t.Fatalf("grupos de datos inesperados: %+v", preview.Data)
	}
	if !slices.Equal(preview.Running, []int{42}) {
		t.Fatalf("falta la exploración en curso: %v", preview.Running)
	}
	if !fileExists(filepath.Join(env.home, "memory", "sessions.db")) {
		t.Fatal("la vista previa no borra nada")
	}
}

// TestUninstallStopsRunningMemoryAndRemovesALeftoverHome: termina la exploración en curso antes de
// borrar y desinstala aunque solo quede <home> (sin bin/ ni registro).
func TestUninstallStopsRunningMemoryAndRemovesALeftoverHome(t *testing.T) {
	env, _ := testEnvironment(t)
	writeText(t, filepath.Join(env.home, "models", "blink", "model.bin"), "x")
	var killed []int
	env.cli.run = func(_ string, args ...string) ([]byte, error) { return []byte(`{"running": 7}`), nil }
	env.cli.kill = func(pid int) error { killed = append(killed, pid); return nil }
	if err := uninstall(env, UninstallKeep{}, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	if dirExists(env.home) || !slices.Equal(killed, []int{7}) {
		t.Fatalf("home=%v killed=%v", dirExists(env.home), killed)
	}
}

// Lo que no se pudo quitar no se anuncia como quitado: queda el aviso del error.
func TestUninstallDoesNotReportFailedRemovalAsDone(t *testing.T) {
	env, _ := testEnvironment(t)
	other := filepath.Join(env.userHome, "notas", "README.md")
	writeText(t, other, "no es la skill")
	if err := recordInstallation(env, "Cursor", kindSkill, other); err != nil {
		t.Fatal(err)
	}
	ui := &recordingUI{}
	if err := uninstall(env, UninstallKeep{}, ui); err == nil {
		t.Fatal("tenía que avisar que quedaron cosas sin desinstalar")
	}
	if ui.contains("Quitado: "+other) || !ui.contains("no es la skill de unicorn") || !fileExists(other) {
		t.Fatalf("mensajes %q", ui.messages)
	}
}

// keepHome llena <home> con un archivo de cada grupo y devuelve sus rutas relativas.
func keepHome(t *testing.T, env environment) map[string]string {
	t.Helper()
	files := map[string]string{
		"stats.json": groupStats, "stats.lock": groupStats,
		"unicorn.toml": groupConfig, "memory/relations.db": groupMemory, "memory/events.jsonl": groupMemory,
		"models/blink-code-16m/model.onnx": groupModels,
		"apis.toml":                        groupLegacy, "memory/sessions-setup.json": groupLegacy, "memory/calibrate/trial-1.log": groupLegacy,
		"memory/sessions.db": groupLegacy, "memory/sessions-events.jsonl": groupLegacy, "models/gemma-4-e4b/model.gguf": groupLegacy,
		"llama/cpu/llama-server": groupLegacy, "memory/llama-server.log": groupLegacy, "tmp/sources.db": groupLegacy,
		"after/1.txt": groupAlways, "logs/dev.jsonl": groupAlways, "foo.txt": groupAlways,
	}
	for rel := range files {
		writeText(t, filepath.Join(env.home, filepath.FromSlash(rel)), rel)
	}
	return files
}

// TestUninstallKeepsOnlyWhatIsChecked: cada casilla conserva exactamente su grupo; binarios,
// registro y lo no clasificado se borran siempre; los restos de versiones anteriores quedan salvo
// que se pida limpiarlos.
func TestUninstallKeepsOnlyWhatIsChecked(t *testing.T) {
	for _, keep := range []UninstallKeep{
		{}, {CleanLegacy: true}, {Memory: true}, {Config: true}, {Models: true}, {Stats: true},
		{Memory: true, Config: true, Models: true, Stats: true, CleanLegacy: true},
	} {
		env, _, _ := installedEnvironment(t)
		files := keepHome(t, env)
		ui := &recordingUI{}
		if err := uninstall(env, keep, ui); err != nil {
			t.Fatal(err)
		}
		if keep == (UninstallKeep{}) && (ui.contains("por completo") || !ui.contains("restos de versiones anteriores")) {
			t.Errorf("con restos sin borrar no debe decir desinstalado por completo: %q", ui.messages)
		}
		if keep == (UninstallKeep{CleanLegacy: true}) && !ui.contains("por completo") {
			t.Errorf("sin nada conservado debe decir desinstalado por completo: %q", ui.messages)
		}
		for rel, group := range files {
			if got, want := fileExists(filepath.Join(env.home, filepath.FromSlash(rel))), keep.keeps(group); got != want {
				t.Errorf("%+v: %s existe=%v, se esperaba %v", keep, rel, got, want)
			}
		}
		for _, gone := range []string{binDir(env.home), registryPath(env.home), filepath.Join(env.home, "after")} {
			if _, err := os.Stat(gone); !os.IsNotExist(err) {
				t.Errorf("%+v: debía borrarse %s", keep, gone)
			}
		}
		if installationStarted(env) || installationComplete(env) {
			t.Errorf("%+v: lo conservado no debe parecer una instalación", keep)
		}
	}
}

// TestUninstallPreviewIncludesEmptyLegacyFile: un resto vacío (0 bytes) también aparece en la
// vista previa, igual que lo detecta hasLegacyFiles al borrar.
func TestUninstallPreviewIncludesEmptyLegacyFile(t *testing.T) {
	env, _ := testEnvironment(t)
	writeText(t, filepath.Join(env.home, "apis.toml"), "")
	preview, err := previewUninstall(env)
	if err != nil {
		t.Fatal(err)
	}
	if !slices.ContainsFunc(preview.Data, func(g DataGroup) bool { return g.Name == groupLegacy }) {
		t.Fatalf("un resto vacío debe aparecer en Data: %+v", preview.Data)
	}
}

// TestPreviewMatchesWhatIsRemoved: los bytes de cada grupo en la vista previa son los que
// quedan al conservarlo.
func TestPreviewMatchesWhatIsRemoved(t *testing.T) {
	env, _, _ := installedEnvironment(t)
	keepHome(t, env)
	preview, err := previewUninstall(env)
	if err != nil {
		t.Fatal(err)
	}
	if err := uninstall(env, UninstallKeep{Memory: true, Config: true, CleanLegacy: true}, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	var want, left int64
	for _, group := range preview.Data {
		if group.Name == groupMemory || group.Name == groupConfig {
			want += group.Bytes
		}
	}
	for _, group := range homeData(env.home) {
		left += group.Bytes
	}
	if want == 0 || left != want {
		t.Fatalf("la vista previa decía %d bytes conservados y quedaron %d", want, left)
	}
}

// TestSharedSkillFolderStaysForAChosenClient: Codex y Zed comparten ~/.agents/skills; desmarcar
// Codex no quita la skill mientras Zed siga elegido, pero sí su hook.
func TestSharedSkillFolderStaysForAChosenClient(t *testing.T) {
	env, _, codexHome := installedEnvironment(t)
	plan := Plan{Lang: spanish, Modify: true, Clients: []Client{clientNamed("Zed")}, Profiles: chosenProfiles{}}
	if _, err := applySelection(plan, env, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	if !fileExists(filepath.Join(env.userHome, ".agents", "skills", "unicorn", "SKILL.md")) {
		t.Error("se quitó la skill compartida con un cliente elegido")
	}
	if got := readText(t, filepath.Join(codexHome, "hooks.json")); strings.Contains(got, " hook ") {
		t.Errorf("quedó el hook de Codex:\n%s", got)
	}
}
