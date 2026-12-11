package main

import (
	"encoding/json"
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

const testBin = "C:/Users/ana/.unicorn/bin/unicorn.exe"

func TestMiniMaxAndAntigravityLifecycle(t *testing.T) {
	for _, shared := range []bool{false, true} {
		service, _, _ := testService(t)
		home := service.env.userHome
		profile := filepath.Join(home, ".minimax-work")
		touch(t, filepath.Join(profile, "config.yaml"), "")
		mini := filepath.Join(profile, "hooks.json")
		anti := filepath.Join(home, ".gemini", "config", "hooks.json")
		originals := map[string]string{
			mini: `{"enabled":true,"hooks":{"PreToolUse":[{"hooks":[{"command":"echo unicorn hook test"}]}]}}`,
			anti: `{"mine":{"Stop":[{"command":"echo stop"}]}}`,
		}
		if shared {
			for path, content := range originals {
				touch(t, path, content)
			}
		}
		req := ApplyRequest{Clients: []string{minimaxName, "Antigravity"}, Profiles: map[string][]string{minimaxName: {profile}}}
		if _, err := service.Install(req); err != nil {
			t.Fatal(err)
		}
		if _, err := service.Reapply(); err != nil {
			t.Fatal(err)
		}
		for _, tc := range []struct{ path, root, agent, matcher string }{
			{mini, "hooks", "minimax", "bash"}, {anti, "unicorn", "antigravity", "run_command"},
		} {
			data := []byte(readText(t, tc.path))
			var doc map[string]json.RawMessage
			if err := json.Unmarshal(data, &doc); err != nil {
				t.Fatal(err)
			}
			if tc.path == mini && string(doc["enabled"]) != "true" {
				t.Fatal("MiniMax hooks disabled")
			}
			pre := elementsAt(data, []string{tc.root, "PreToolUse"})
			start := elementsAt(data, []string{tc.root, "SessionStart"})
			if len(pre) == 0 || len(start) != 1 || strings.Count(string(data), "--agent "+tc.agent) != 2 {
				t.Fatalf("unexpected events: %s", data)
			}
			var group struct {
				Matcher string
				Hooks   []struct{ Command string }
			}
			if json.Unmarshal(pre[len(pre)-1], &group) != nil || group.Matcher != tc.matcher || len(group.Hooks) != 1 || !strings.HasSuffix(group.Hooks[0].Command, " hook pre-tool --agent "+tc.agent) {
				t.Fatalf("pre: %s", data)
			}
			handler := start[0]
			if tc.path == mini {
				handler = elementsAt(handler, []string{"hooks"})[0]
			}
			var direct struct{ Command string }
			if json.Unmarshal(handler, &direct) != nil || !strings.HasSuffix(direct.Command, " hook session-start --agent "+tc.agent) {
				t.Fatalf("start: %s", data)
			}
		}
		checkRemoved := func() {
			t.Helper()
			for path, original := range originals {
				if shared {
					if got := readText(t, path); got != original {
						t.Fatalf("lost user settings: %s", got)
					}
				} else if fileExists(path) {
					t.Fatalf("leftover: %s", path)
				}
			}
		}
		if _, err := service.Apply(ApplyRequest{Clients: []string{"Cursor"}}); err != nil {
			t.Fatal(err)
		}
		checkRemoved()
		if _, err := service.Apply(req); err != nil {
			t.Fatal(err)
		}
		if err := service.Uninstall(UninstallKeep{}); err != nil {
			t.Fatal(err)
		}
		checkRemoved()
	}
}

func TestMiniMaxDisabledHooksStayDisabled(t *testing.T) {
	spec := *clientNamed(minimaxName).hook
	for _, data := range []string{`{"enabled":false,"hooks":{}}`, `{"hooks":{"SessionStart":[{"hooks":[{"command":"other"}]}]}}`} {
		if _, err := mergeHooks([]byte(data), testBin, spec); !errors.Is(err, errUnmergeable) {
			t.Fatalf("expected manual step: %v", err)
		}
	}
}

func TestStripEmptyContainerIgnoresFormatting(t *testing.T) {
	mini := *clientNamed(minimaxName).hook
	anti := *clientNamed("Antigravity").hook
	for _, tc := range []struct {
		spec  hookSpec
		data  string
		empty bool
	}{
		{mini, "{\n  \"enabled\": true,\n  \"hooks\": {\n  }\n}\n", true},
		{anti, "{ \"unicorn\" : { } }", true},
		// lo de la persona se conserva, aunque los hooks de unicorn ya no estén
		{mini, `{"enabled": true, "hooks": {}, "timeout": 5}`, false},
		{anti, `{"unicorn": {}, "mine": {"Stop": []}}`, false},
	} {
		got := stripEmptyContainer([]byte(tc.data), tc.spec)
		if emptyHookDocument(got) != tc.empty {
			t.Fatalf("%s: quedó %s", tc.spec.agent, got)
		}
	}
}

func TestMixedHookGroupKeepsOtherHandlers(t *testing.T) {
	for _, name := range []string{minimaxName, "Antigravity"} {
		spec := *clientNamed(name).hook
		event := spec.events[0]
		keys := spec.eventKeys(event)
		group := json.RawMessage(`{"hooks":[{"command":"other"},{"command":"unicorn hook pre-tool --agent ` + spec.agent + `"}]}`)
		data, err := upsertElement(nil, keys, group, func([]byte) bool { return false })
		if err != nil || !containsHooks(data, spec) {
			t.Fatalf("not detected: %s %v", data, err)
		}
		got, err := removeHooks(data, spec)
		if err != nil || containsHooks(got, spec) || !strings.Contains(string(got), `"other"`) {
			t.Fatalf("mixed group: %s %v", got, err)
		}
	}
}

// hookPlan instala en el perfil por defecto de Claude Code y de Codex.
func hookPlan(env environment, names ...string) Plan {
	plan := Plan{
		Lang: spanish,
		Profiles: chosenProfiles{
			claudeCodeName: {filepath.Join(env.userHome, ".claude")},
			codexName:      {filepath.Join(env.userHome, ".codex")},
		},
	}
	for _, name := range names {
		plan.Clients = append(plan.Clients, clientNamed(name))
	}
	return plan
}

func hookEnv(t *testing.T) environment {
	t.Helper()
	env, _ := testEnvironment(t)
	return env
}

// installTestHooks instala los hooks de los clientes con hookPlan.
func installTestHooks(t *testing.T, env environment, bin string, ui UI, names ...string) {
	t.Helper()
	if _, _, err := installHooks(hookPlan(env, names...), bin, env, ui); err != nil {
		t.Fatal(err)
	}
}

func TestHooksCreateMissingFile(t *testing.T) {
	env := hookEnv(t)
	installTestHooks(t, env, testBin, &recordingUI{}, "Claude Code")
	want := `{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Bash|PowerShell|Grep|Glob|WebSearch|WebFetch|Edit|Write|MultiEdit|NotebookEdit",
        "hooks": [
          {
            "type": "command",
            "command": "` + testBin + ` hook pre-tool --agent claude"
          }
        ]
      },
      {
        "matcher": "Read",
        "hooks": [` + readHandlers + `
        ]
      }
    ],
    "PostToolUse": [
      {
        "matcher": "Bash|PowerShell",
        "hooks": [
          {
            "type": "command",
            "command": "` + testBin + ` hook post-tool --agent claude"
          }
        ]
      }
    ],
    "SessionStart": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "` + testBin + ` hook session-start --agent claude"
          }
        ]
      }
    ]
  }
}
`
	if got := readText(t, filepath.Join(env.userHome, ".claude", "settings.json")); got != want {
		t.Fatalf("got:\n%s\nwant:\n%s", got, want)
	}
}

// readHandlers son los handlers del grupo `Read` de Claude Code, uno por extensión con `if`.
var readHandlers = func() string {
	var parts []string
	for _, when := range opaqueReads.when {
		parts = append(parts, `
          {
            "type": "command",
            "if": "`+when+`",
            "command": "`+testBin+` hook pre-tool --agent claude"
          }`)
	}
	return strings.Join(parts, ",")
}()

func TestHooksKeepOtherHooksAndSettingsByteForByte(t *testing.T) {
	env := hookEnv(t)
	path := filepath.Join(env.userHome, ".claude", "settings.json")
	original := "{\n\t\"model\": \"opus\",\n\t\"hooks\": {\n\t\t\"PreToolUse\": [\n\t\t\t{\"matcher\": \"Bash\", \"hooks\": [{\"type\": \"command\", \"command\":  \"x\"}]}\n\t\t]\n\t}\n}\n"
	writeText(t, path, original)

	installTestHooks(t, env, testBin, &recordingUI{}, "Claude Code")
	got := readText(t, path)
	for _, kept := range []string{"\t\"model\": \"opus\",\n", "\t\t\t{\"matcher\": \"Bash\", \"hooks\": [{\"type\": \"command\", \"command\":  \"x\"}]},\n\t\t\t{"} {
		if !strings.Contains(got, kept) {
			t.Fatalf("se perdió %q en:\n%s", kept, got)
		}
	}
	// pre-tool, uno por extensión de `Read`, post-tool y session-start
	if want := 3 + len(opaqueReads.when); strings.Count(got, " hook ") != want {
		t.Fatalf("se esperaban %d hooks de unicorn:\n%s", want, got)
	}
	installTestHooks(t, env, testBin, &recordingUI{}, "Claude Code")
	if _, err := os.Stat(path + ".bak-unicorn"); err == nil {
		t.Fatal("no debería haber respaldo")
	}

	removed, err := removeHooks([]byte(got), *clientNamed(claudeCodeName).hook)
	if err != nil || string(removed) != original {
		t.Fatalf("quitar debía dejar el original (%v):\n%s", err, removed)
	}
}

func TestHooksReinstallReplacesWithoutDuplicating(t *testing.T) {
	env := hookEnv(t)
	for _, bin := range []string{"/old/unicorn", testBin, testBin} {
		installTestHooks(t, env, bin, &recordingUI{}, "Codex")
	}
	got := readText(t, filepath.Join(env.userHome, ".codex", "hooks.json"))
	if strings.Count(got, " hook ") != 2 || strings.Contains(got, "/old/") || !strings.Contains(got, testBin+" hook pre-tool --agent codex") {
		t.Fatalf("reinstalación incorrecta:\n%s", got)
	}
	// Claude Code tiene dos grupos en `PreToolUse`: ninguno se duplica
	for _, bin := range []string{"/old/unicorn", testBin} {
		installTestHooks(t, env, bin, &recordingUI{}, "Claude Code")
	}
	got = readText(t, filepath.Join(env.userHome, ".claude", "settings.json"))
	if strings.Count(got, " hook ") != 3+len(opaqueReads.when) || strings.Contains(got, "/old/") {
		t.Fatalf("reinstalación incorrecta:\n%s", got)
	}
}

func TestHooksCompactFile(t *testing.T) {
	data := []byte(`{"hooks":{"PreToolUse":[{"hooks":[{"command":"x"}]}]}}`)
	merged, err := mergeHooks(data, testBin, *clientNamed("Qoder CLI").hook)
	if err != nil {
		t.Fatal(err)
	}
	want := `{"hooks":{"PreToolUse":[{"hooks":[{"command":"x"}]},{"matcher":"Bash","hooks":[{"type":"command","command":"` +
		testBin + ` hook pre-tool --agent qoder"}]}],"SessionStart":[{"hooks":[{"type":"command","command":"` +
		testBin + ` hook session-start --agent qoder"}]}]}}`
	if string(merged) != want {
		t.Fatalf("got  %s\nwant %s", merged, want)
	}
}

func TestHooksJSONCIsNotTouched(t *testing.T) {
	env := hookEnv(t)
	path := filepath.Join(env.userHome, ".gemini", "settings.json")
	original := "{\n  // mis ajustes\n  \"theme\": \"dark\"\n}\n"
	writeText(t, path, original)
	_, next, err := installHooks(hookPlan(env, "Gemini CLI"), testBin, env, &recordingUI{})
	if err != nil {
		t.Fatal(err)
	}
	if readText(t, path) != original {
		t.Fatal("se modificó un archivo con comentarios")
	}
	if len(next) != 1 || next[0].Kind != "manual" || next[0].File != path || !strings.Contains(next[0].Snippet, "BeforeTool") {
		t.Fatalf("falta el paso manual con el bloque: %+v", next)
	}
}

func TestHooksRejectUnexpectedShapes(t *testing.T) {
	for _, data := range []string{`{"hooks": []}`, `{"hooks": {"PreToolUse": {}}}`, `[1]`} {
		if _, err := mergeHooks([]byte(data), testBin, *clientNamed(codexName).hook); !errors.Is(err, errUnmergeable) {
			t.Errorf("%s: error = %v, se esperaba errUnmergeable", data, err)
		}
	}
}

func TestEachClientGetsItsFileMatcherAndAgent(t *testing.T) {
	cases := []struct{ client, file, event, matcher, agent string }{
		{"Claude Code", ".claude/settings.json", "PreToolUse", "Bash|PowerShell|Grep|Glob|WebSearch|WebFetch|Edit|Write|MultiEdit|NotebookEdit", "claude"},
		{"Codex", ".codex/hooks.json", "PreToolUse", "Bash", "codex"},
		{"Qwen Code", ".qwen/settings.json", "PreToolUse", "run_shell_command|grep_search|glob|list_directory|web_search|web_fetch", "qwen"},
		{"Qoder CLI", ".qoder/settings.json", "PreToolUse", "Bash", "qoder"},
		{"Devin Local", "", "PreToolUse", "exec", "devin"},
		{"Gemini CLI", ".gemini/settings.json", "BeforeTool", "run_shell_command|grep_search|search_file_content|glob|list_directory|google_web_search|web_fetch", "gemini"},
	}
	for _, tc := range cases {
		env := hookEnv(t)
		installTestHooks(t, env, testBin, &recordingUI{}, tc.client)
		file := filepath.Join(env.userHome, filepath.FromSlash(tc.file))
		if tc.client == "Devin Local" {
			file = env.appConfigPath("devin/config.json")
		}
		got := readText(t, file)
		for _, part := range []string{`"` + tc.event + `"`, `"matcher": "` + tc.matcher + `"`, "--agent " + tc.agent + `"`, `"SessionStart"`} {
			if !strings.Contains(got, part) {
				t.Errorf("%s: falta %s en:\n%s", tc.client, part, got)
			}
		}
	}
}

// TestHooksGoToEveryChosenProfile: Claude Code y Codex reciben el hook en cada perfil elegido.
func TestHooksGoToEveryChosenProfile(t *testing.T) {
	env := hookEnv(t)
	codexHome, codexWork := t.TempDir(), filepath.Join(env.userHome, ".codex-work")
	claudePersonal := filepath.Join(env.userHome, ".claude-personal")
	plan := Plan{
		Lang:     spanish,
		Clients:  []Client{clientNamed("Claude Code"), clientNamed("Codex"), clientNamed("Qwen Code"), clientNamed("Devin Local")},
		Profiles: chosenProfiles{claudeCodeName: {claudePersonal}, codexName: {codexHome, codexWork}},
	}
	files, _, err := installHooks(plan, testBin, env, &recordingUI{})
	if err != nil {
		t.Fatal(err)
	}
	if len(files) != 5 {
		t.Fatalf("archivos con hooks: %v", files)
	}
	if fileExists(filepath.Join(env.userHome, ".claude", "settings.json")) {
		t.Error("el perfil no elegido no debe recibir el hook")
	}
	for _, file := range []string{
		filepath.Join(claudePersonal, "settings.json"),
		filepath.Join(codexHome, "hooks.json"),
		filepath.Join(codexWork, "hooks.json"),
		filepath.Join(env.userHome, ".qwen", "settings.json"),
		env.appConfigPath("devin/config.json"),
	} {
		if !strings.Contains(readText(t, file), " hook pre-tool ") {
			t.Errorf("faltan los hooks en %s", file)
		}
	}
}

func TestHookCommandWithSpacesUsesThePath(t *testing.T) {
	spec := *clientNamed(codexName).hook
	// rutas con el separador del sistema: en Linux y macOS `\` no es separador
	spaced := filepath.Join(string(filepath.Separator)+"Users", "Juan Quiroga", ".unicorn", "bin", "unicorn.exe")
	if got := hookCommand(spaced, spec, sessionStart); got != "unicorn hook session-start --agent codex" {
		t.Errorf("con espacios: %s", got)
	}
	plain := filepath.Join(string(filepath.Separator)+"Users", "ana", ".unicorn", "bin", "unicorn.exe")
	if got := hookCommand(plain, spec, sessionStart); got != "/Users/ana/.unicorn/bin/unicorn.exe hook session-start --agent codex" {
		t.Errorf("sin espacios: %s", got)
	}
	// Claude Code corre los hooks en bash: la ruta va entre comillas y no depende del PATH
	claude := *clientNamed(claudeCodeName).hook
	if got := hookCommand(spaced, claude, sessionStart); got != `"/Users/Juan Quiroga/.unicorn/bin/unicorn.exe" hook session-start --agent claude` {
		t.Errorf("Claude con espacios: %s", got)
	}
}

// TestCopilotGetsItsOwnHooksFile: Copilot CLI lee cada `hooks/*.json`; unicorn escribe el suyo
// entero (con `COPILOT_HOME` si está), lo reinstala igual y desinstalar lo borra.
func TestCopilotGetsItsOwnHooksFile(t *testing.T) {
	env := hookEnv(t)
	for range 2 {
		installTestHooks(t, env, testBin, &recordingUI{}, "GitHub Copilot")
	}
	path := filepath.Join(env.userHome, ".copilot", "hooks", "unicorn.json")
	want := `{
  "version": 1,
  "hooks": {
    "postToolUse": [
      {
        "type": "command",
        "matcher": "bash|powershell",
        "command": "` + testBin + ` hook post-tool --agent copilot"
      }
    ]
  }
}
`
	got := readText(t, path)
	if got != want {
		t.Fatalf("got:\n%s\nwant:\n%s", got, want)
	}
	spec := *clientNamed("GitHub Copilot").hook
	if !containsHooks([]byte(got), spec) {
		t.Fatal("no reconoce su propio archivo")
	}
	if err := removeHookEntries(installation{Client: "GitHub Copilot", File: path}, env, &recordingUI{}); err != nil || fileExists(path) {
		t.Fatalf("desinstalar debía borrar el archivo (%v)", err)
	}

	moved := t.TempDir()
	env.getenv = func(name string) string {
		if name == "COPILOT_HOME" {
			return moved
		}
		return ""
	}
	installTestHooks(t, env, testBin, &recordingUI{}, "GitHub Copilot")
	if !fileExists(filepath.Join(moved, "hooks", "unicorn.json")) {
		t.Fatal("con COPILOT_HOME el archivo va a esa carpeta")
	}
}

func TestRemoveHooksPositions(t *testing.T) {
	mine := `{"hooks": [{"command": "unicorn hook pre-tool --agent codex"}]}`
	other := `{"hooks": [{"command": "x"}]}`
	cases := []struct{ name, in, want string }{
		{"único", `{"hooks": {"PreToolUse": [` + mine + `]}, "a": 1}`, `{"hooks": {}, "a": 1}`},
		{"primero", `{"hooks": {"PreToolUse": [` + mine + `, ` + other + `]}}`, `{"hooks": {"PreToolUse": [` + other + `]}}`},
		{"último", `{"hooks": {"PreToolUse": [` + other + `, ` + mine + `]}}`, `{"hooks": {"PreToolUse": [` + other + `]}}`},
		{"ausente", `{"hooks": {"PreToolUse": [` + other + `]}}`, `{"hooks": {"PreToolUse": [` + other + `]}}`},
		{"sin hooks", `{"x": 1}`, `{"x": 1}`},
	}
	for _, tc := range cases {
		got, err := removeHooks([]byte(tc.in), *clientNamed(codexName).hook)
		if err != nil || string(got) != tc.want {
			t.Errorf("%s: got %s (%v), want %s", tc.name, got, err, tc.want)
		}
	}
}

// TestHooksKeepCRLFAndTabs fija la salida exacta sobre un archivo con CRLF y sangría de tab: el
// arreglo vacío se llena y uno con elementos suma el de unicorn al final, con el mismo estilo.
func TestHooksKeepCRLFAndTabs(t *testing.T) {
	group := func(matcher, arg string) string {
		m := ""
		if matcher != "" {
			m = "\t\t\t\t\"matcher\": \"" + matcher + "\",\r\n"
		}
		return "\t\t\t{\r\n" + m + "\t\t\t\t\"hooks\": [\r\n\t\t\t\t\t{\r\n\t\t\t\t\t\t\"type\": \"command\",\r\n" +
			"\t\t\t\t\t\t\"command\": \"" + testBin + " hook " + arg + " --agent qoder\"\r\n\t\t\t\t\t}\r\n\t\t\t\t]\r\n\t\t\t}"
	}
	session := "\t\t\"SessionStart\": [\r\n" + group("", "session-start") + "\r\n\t\t]\r\n\t}\r\n}\r\n"
	cases := []struct{ in, want string }{
		{
			"{\r\n\t\"hooks\": {\r\n\t\t\"PreToolUse\": []\r\n\t}\r\n}\r\n",
			"{\r\n\t\"hooks\": {\r\n\t\t\"PreToolUse\": [\r\n" + group("Bash", "pre-tool") + "\r\n\t\t],\r\n" + session,
		},
		{
			"{\r\n\t\"model\": \"x\",\r\n\t\"hooks\": {\r\n\t\t\"PreToolUse\": [\r\n\t\t\t{\"matcher\": \"Other\", \"hooks\": []}\r\n\t\t]\r\n\t}\r\n}\r\n",
			"{\r\n\t\"model\": \"x\",\r\n\t\"hooks\": {\r\n\t\t\"PreToolUse\": [\r\n\t\t\t{\"matcher\": \"Other\", \"hooks\": []},\r\n" +
				group("Bash", "pre-tool") + "\r\n\t\t],\r\n" + session,
		},
	}
	for _, tc := range cases {
		got, err := mergeHooks([]byte(tc.in), testBin, *clientNamed("Qoder CLI").hook)
		if err != nil || string(got) != tc.want {
			t.Fatalf("salida %q, %v\nquería %q", got, err, tc.want)
		}
	}
}

// TestRemoveHookEntriesDeletesEmptyFile: un archivo que solo tenía los hooks de unicorn se borra;
// con otra clave, queda sin los hooks.
func TestRemoveHookEntriesDeletesEmptyFile(t *testing.T) {
	env := hookEnv(t)
	path := filepath.Join(env.userHome, ".codex", "hooks.json")
	installTestHooks(t, env, testBin, &recordingUI{}, "Codex")
	if err := removeHookEntries(installation{Client: codexName, Kind: kindHook, File: path}, env, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	if fileExists(path) {
		t.Fatalf("el archivo vacío debía borrarse:\n%s", readText(t, path))
	}

	settings := filepath.Join(env.userHome, ".claude", "settings.json")
	writeText(t, settings, "{\"model\": \"opus\"}\n")
	installTestHooks(t, env, testBin, &recordingUI{}, "Claude Code")
	if err := removeHookEntries(installation{Client: claudeCodeName, Kind: kindHook, File: settings}, env, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	if got := readText(t, settings); !strings.Contains(got, `"model": "opus"`) || strings.Contains(got, " hook ") {
		t.Fatalf("debía quedar la configuración sin hooks:\n%s", got)
	}
}

func TestEmptyHookDocument(t *testing.T) {
	for in, want := range map[string]bool{
		`{}`: true, `{"hooks": {}}`: true, "{\n  \"hooks\": {}\n}\n": true,
		`{"hooks": {"PreToolUse": []}}`: false, `{"hooks": {}, "model": "x"}`: false, `{"model": "x"}`: false, `not json`: false,
	} {
		if got := emptyHookDocument([]byte(in)); got != want {
			t.Errorf("%s: got %v, want %v", in, got, want)
		}
	}
}

// withHook reemplaza el hook de un cliente de la tabla durante el test.
func withHook(t *testing.T, name string, edit func(spec *hookSpec)) {
	t.Helper()
	i := indexOfClient(name)
	original := clients[i].hook
	t.Cleanup(func() { clients[i].hook = original })
	spec := *original
	edit(&spec)
	clients[i].hook = &spec
}

// TestDeactivateRunsForEveryHookFile: desactivar es parte del contrato común, no de los scripts:
// un hook fusionado en JSON también lo corre antes de quitarse. Si falla, se avisa el comando y
// el hook se quita igual.
func TestDeactivateRunsForEveryHookFile(t *testing.T) {
	env := hookEnv(t)
	var deactivated []string
	withHook(t, codexName, func(spec *hookSpec) {
		spec.deactivate = func(_ environment, file string) (string, error) {
			deactivated = append(deactivated, file)
			return "codex hooks disable", errors.New("busy")
		}
	})
	path := filepath.Join(env.userHome, ".codex", "hooks.json")
	installTestHooks(t, env, testBin, &recordingUI{}, codexName)
	ui := &recordingUI{}
	if err := removeHookEntries(installation{Client: codexName, Kind: kindHook, File: path}, env, ui); err != nil {
		t.Fatal(err)
	}
	if len(deactivated) != 1 || deactivated[0] != path || fileExists(path) || !ui.contains("`codex hooks disable`") {
		t.Fatalf("desactivación %v, archivo %v, avisos %v", deactivated, fileExists(path), ui.messages)
	}
}

// TestRemoteTerminalAppliesToEveryMergedFile: la terminal remota se decide en el punto común:
// un JSON fusionado tampoco registra pre-tool, y pasar de local a remota quita los que había.
func TestRemoteTerminalAppliesToEveryMergedFile(t *testing.T) {
	remote := false
	spec := *clientNamed(claudeCodeName).hook
	spec.remoteTerminal = func([]byte) bool { return remote }
	local, err := mergeHooks([]byte("{}"), testBin, spec)
	if err != nil || !strings.Contains(string(local), "hook pre-tool") {
		t.Fatalf("local (%v):\n%s", err, local)
	}
	remote = true
	got, err := mergeHooks(local, testBin, spec)
	if err != nil || strings.Contains(string(got), "hook pre-tool") || !strings.Contains(string(got), "hook session-start") {
		t.Fatalf("remota (%v):\n%s", err, got)
	}
}

// TestPathWarningOnlyWhenAHookCallsUnicornByName: con una ruta con espacios fuera del PATH, el
// aviso sale solo si algún hook quedó llamando a `unicorn` por nombre; Claude Code y Hermes
// usan la ruta entre comillas.
func TestPathWarningOnlyWhenAHookCallsUnicornByName(t *testing.T) {
	bin := "C:/Program Files/unicorn/unicorn.exe"
	warned := func(names ...string) bool {
		env := hookEnv(t)
		ui := &recordingUI{}
		installTestHooks(t, env, bin, ui, names...)
		return ui.contains("del PATH (la ruta tiene espacios)")
	}
	if warned(claudeCodeName) {
		t.Fatal("Claude Code usa la ruta entre comillas: no hace falta el PATH")
	}
	if !warned(claudeCodeName, codexName) {
		t.Fatal("Codex llama a unicorn por nombre: falta el aviso")
	}
}
