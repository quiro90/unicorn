package main

import (
	"path/filepath"
	"runtime"
	"slices"
	"testing"
)

// clientTargets es lo que el manager escribe para un cliente: carpetas de skills, archivos
// de hooks y el aviso del hook.
type clientTargets struct {
	skills, hooks []string
	note          [2]string // es, en
}

// TestClientTargets fija, para cada cliente, dónde van la skill y los hooks, con y sin las
// variables de directorio, y el aviso que recibe la persona. Es la red de la tabla de clientes.
func TestClientTargets(t *testing.T) {
	env, _ := testEnvironment(t)
	home := env.userHome
	at := func(parts ...string) string { return filepath.Join(append([]string{home}, parts...)...) }
	chosen := chosenProfiles{
		claudeCodeName: []string{at(".claude"), at(".claude-work")},
		minimaxName:    []string{at(".minimax-work")},
		codexName:      []string{at(".codex"), at(".codex-b")},
		"Hermes Agent": []string{at(".hermes"), at(".hermes", "profiles", "coder")},
		"OpenClaw":     []string{at(".openclaw-work")},
	}
	codexNote := [2]string{"Codex: aprueba el hook una vez con /hooks.", "Codex: approve the hook once with /hooks."}
	qoderNote := [2]string{"Qoder: reinicia el IDE para que lea los hooks.", "Qoder: restart the IDE so it loads the hooks."}
	copilotNote := [2]string{"Copilot CLI: reinicia la CLI para que lea el hook.", "Copilot CLI: restart the CLI so it loads the hook."}
	piNote := [2]string{"Pi: reinicia Pi o usa /reload para cargar la extensión.", "Pi: restart Pi or run /reload to load the extension."}
	devinDefault := at(".config", "devin")

	base := map[string]clientTargets{
		codexName:        {skills: []string{at(".agents", "skills")}, hooks: []string{at(".codex", "hooks.json"), at(".codex-b", "hooks.json")}, note: codexNote},
		claudeCodeName:   {skills: []string{at(".claude", "skills"), at(".claude-work", "skills")}, hooks: []string{at(".claude", "settings.json"), at(".claude-work", "settings.json")}},
		"GitHub Copilot": {skills: []string{at(".copilot", "skills")}, hooks: []string{at(".copilot", "hooks", "unicorn.json")}, note: copilotNote},
		"Cursor":         {skills: []string{at(".cursor", "skills")}},
		"OpenCode":       {skills: []string{at(".config", "opencode", "skills")}},
		"Qoder CLI":      {skills: []string{at(".qoder", "skills")}, hooks: []string{at(".qoder", "settings.json")}, note: qoderNote},
		"Gemini CLI":     {skills: []string{at(".gemini", "skills")}, hooks: []string{at(".gemini", "settings.json")}},
		"Antigravity":    {skills: []string{at(".gemini", "config", "skills")}, hooks: []string{at(".gemini", "config", "hooks.json")}},
		"Qwen Code":      {skills: []string{at(".qwen", "skills")}, hooks: []string{at(".qwen", "settings.json")}},
		"Cline":          {skills: []string{at(".cline", "skills")}},
		"Devin Local":    {skills: []string{filepath.Join(devinDefault, "skills")}, hooks: []string{filepath.Join(devinDefault, "config.json")}},
		"DAEX":           {skills: []string{at(".agents", "skills")}},
		"Zed":            {skills: []string{at(".agents", "skills")}},
		"Pi":             {skills: []string{at(".agents", "skills")}, hooks: []string{at(".pi", "agent", "extensions", "unicorn.ts")}, note: piNote},
		minimaxName:      {skills: []string{at(".minimax-work", "skills")}, hooks: []string{at(".minimax-work", "hooks.json")}},
		"Hermes Agent": {skills: []string{at(".hermes", "skills"), at(".hermes", "profiles", "coder", "skills")},
			hooks: []string{at(".hermes", "config.yaml"), at(".hermes", "profiles", "coder", "config.yaml")}, note: clientNamed("Hermes Agent").note},
		"OpenClaw": {skills: []string{at(".openclaw-work", "skills")}, hooks: []string{at(".openclaw-work", "extensions", "unicorn", "index.ts")},
			note: clientNamed("OpenClaw").note},
	}
	check(t, env, chosen, base)

	vars := t.TempDir()
	moved := withVars(env, map[string]string{
		"COPILOT_HOME":        filepath.Join(vars, "copilot"),
		"GEMINI_CLI_HOME":     filepath.Join(vars, "gemini"),
		"QWEN_HOME":           filepath.Join(vars, "qwen"),
		"APPDATA":             filepath.Join(vars, "appdata"),
		"PI_CODING_AGENT_DIR": filepath.Join(vars, "pi"),
	})
	devinMoved := devinDefault
	if runtime.GOOS == "windows" {
		devinMoved = filepath.Join(vars, "appdata", "devin")
	}
	withEnv := map[string]clientTargets{}
	for name, want := range base {
		withEnv[name] = want
	}
	withEnv["GitHub Copilot"] = clientTargets{skills: []string{filepath.Join(vars, "copilot", "skills")},
		hooks: []string{filepath.Join(vars, "copilot", "hooks", "unicorn.json")}, note: copilotNote}
	withEnv["Gemini CLI"] = clientTargets{skills: []string{filepath.Join(vars, "gemini", ".gemini", "skills")}, hooks: []string{filepath.Join(vars, "gemini", ".gemini", "settings.json")}}
	withEnv["Qwen Code"] = clientTargets{skills: []string{filepath.Join(vars, "qwen", "skills")}, hooks: []string{filepath.Join(vars, "qwen", "settings.json")}}
	withEnv["Devin Local"] = clientTargets{skills: []string{filepath.Join(devinMoved, "skills")}, hooks: []string{filepath.Join(devinMoved, "config.json")}}
	withEnv["Pi"] = clientTargets{skills: []string{at(".agents", "skills")}, hooks: []string{filepath.Join(vars, "pi", "extensions", "unicorn.ts")}, note: piNote}
	check(t, moved, chosen, withEnv)
}

func check(t *testing.T, env environment, chosen chosenProfiles, want map[string]clientTargets) {
	t.Helper()
	if len(want) != len(clients) {
		t.Fatalf("la tabla tiene %d clientes y el test %d", len(clients), len(want))
	}
	for _, client := range clients {
		expected, ok := want[client.Name]
		if !ok {
			t.Fatalf("cliente sin caso: %s", client.Name)
		}
		got := clientTargets{
			skills: env.userSkillRoots(client, chosen),
			hooks:  env.userHookFiles(client, chosen),
			note:   [2]string{hookNoteFor(client, spanish), hookNoteFor(client, english)},
		}
		if !slices.Equal(got.skills, expected.skills) || !slices.Equal(got.hooks, expected.hooks) || got.note != expected.note {
			t.Errorf("%s:\n got %+v\nwant %+v", client.Name, got, expected)
		}
		if hasHook(client) != (len(expected.hooks) > 0) {
			t.Errorf("%s: hasHook = %v", client.Name, hasHook(client))
		}
	}
}

func hookNoteFor(client Client, lang language) string { return client.hookNote(lang) }

func TestDetectEffectiveClientDirectory(t *testing.T) {
	for _, tc := range []struct{ name, variable, dir string }{
		{"OpenCode", "", ".config/opencode"},
		{"GitHub Copilot", "COPILOT_HOME", "custom"},
		{"Gemini CLI", "GEMINI_CLI_HOME", "custom/.gemini"},
		{"Qwen Code", "QWEN_HOME", "custom"},
		{"Devin Local", "", ".config/devin"},
	} {
		t.Run(tc.name, func(t *testing.T) {
			env, _ := testEnvironment(t)
			client := clientNamed(tc.name)
			if tc.variable != "" {
				env = withVars(env, map[string]string{tc.variable: filepath.Join(env.userHome, "custom")})
				touch(t, filepath.Join(env.userHome, client.ConfigDir, "unused"), "")
			}
			root := filepath.Join(env.userHome, filepath.FromSlash(tc.dir))
			touch(t, filepath.Join(filepath.Dir(root), "unrelated"), "")
			if clientDetected(env, client) {
				t.Fatal("detected without effective directory")
			}
			touch(t, filepath.Join(root, "settings.json"), "{}")
			if !clientDetected(env, client) {
				t.Fatal("missed effective directory")
			}
		})
	}
}

// TestSharedSkillFolderDoesNotDetect: ~/.agents (de Codex o de cualquiera) no delata a los
// clientes que la comparten; cada uno se detecta por su carpeta propia.
func TestSharedSkillFolderDoesNotDetect(t *testing.T) {
	env, _ := testEnvironment(t)
	env = withVars(env, map[string]string{"APPDATA": filepath.Join(env.userHome, "appdata")})
	touch(t, filepath.Join(env.userHome, ".agents", "skills", "other", "SKILL.md"), "")
	own := map[string]string{
		codexName: filepath.Join(env.userHome, ".codex"),
		"DAEX":    filepath.Join(env.userHome, ".daex"),
		"Zed":     env.appConfigPath("zed"),
		"Pi":      filepath.Join(env.userHome, ".pi", "agent"),
	}
	for name, dir := range own {
		client := clientNamed(name)
		if clientDetected(env, client) {
			t.Fatalf("%s detectado solo por ~/.agents", name)
		}
		touch(t, filepath.Join(dir, "settings.json"), "{}")
		if !clientDetected(env, client) {
			t.Fatalf("%s no detectado con %s", name, dir)
		}
	}
}

// TestDetectByAnyProfileOrMovedDirectory: un cliente con perfiles se detecta por cualquiera
// (sin el principal) y Pi por la carpeta de PI_CODING_AGENT_DIR.
func TestDetectByAnyProfileOrMovedDirectory(t *testing.T) {
	env, _ := testEnvironment(t)
	codex, claude, pi := clientNamed(codexName), clientNamed(claudeCodeName), clientNamed("Pi")
	if clientDetected(env, codex) || clientDetected(env, claude) || clientDetected(env, pi) {
		t.Fatal("detectado sin carpetas")
	}
	touch(t, filepath.Join(env.userHome, ".codex-work", "config.toml"), "")
	touch(t, filepath.Join(env.userHome, ".claude-work", ".claude.json"), "{}")
	if !clientDetected(env, codex) || !clientDetected(env, claude) {
		t.Fatal("no detecta un perfil que no es el principal")
	}
	moved := withVars(env, map[string]string{"PI_CODING_AGENT_DIR": filepath.Join(env.userHome, "pi-home")})
	touch(t, filepath.Join(env.userHome, ".pi", "unused"), "")
	if clientDetected(moved, pi) {
		t.Fatal("Pi detectado por ~/.pi con la carpeta movida")
	}
	touch(t, filepath.Join(env.userHome, "pi-home", "settings.json"), "{}")
	if !clientDetected(moved, pi) {
		t.Fatal("Pi no detectado en PI_CODING_AGENT_DIR")
	}
}

func TestMiniMaxProfileSelection(t *testing.T) {
	service, _, _ := testService(t)
	env := service.env
	work := filepath.Join(env.userHome, ".minimax-work")
	personal := filepath.Join(env.userHome, ".minimax-personal")
	program := filepath.Join(env.userHome, ".minimax-code")
	touch(t, filepath.Join(program, "bin", "mcode"), "")
	if clientDetected(env, clientNamed(minimaxName)) {
		t.Fatal("program detected as profile")
	}
	for _, p := range []string{personal, work} {
		touch(t, filepath.Join(p, "config.yaml"), "")
	}
	if got := env.minimaxProfiles(); !slices.Equal(got, []string{personal, work}) {
		t.Fatalf("profiles: %v", got)
	}
	for _, vars := range []map[string]string{{"MAVIS_DATA_DIR": work}, {"MINIMAX_DATA_DIR": work, "MAVIS_DATA_DIR": personal}} {
		if got := withVars(env, vars).minimaxProfiles(); !slices.Equal(got, []string{work, personal}) {
			t.Fatalf("override: %v", got)
		}
	}
	req := ApplyRequest{Clients: []string{minimaxName}, Profiles: map[string][]string{minimaxName: {program}}}
	if _, err := newPlan(req, env, english); err == nil {
		t.Fatal("accepted program directory")
	}
	req.Profiles[minimaxName] = []string{work}
	if _, err := service.Install(req); err != nil {
		t.Fatal(err)
	}
	skill := func(p string) string { return filepath.Join(p, "skills", "unicorn", "SKILL.md") }
	if !fileExists(skill(work)) || fileExists(skill(personal)) {
		t.Fatal("wrong skill destinations")
	}
	if got := selectedPaths(profilesOf(service.State(), minimaxName)); !slices.Equal(got, []string{work}) {
		t.Fatalf("selection: %v", got)
	}
	if _, err := service.Reapply(); err != nil {
		t.Fatal(err)
	}
	if fileExists(skill(personal)) {
		t.Fatal("reapply changed selection")
	}
	if err := service.Uninstall(UninstallKeep{}); err != nil {
		t.Fatal(err)
	}
	if fileExists(skill(work)) || !fileExists(filepath.Join(work, "config.yaml")) {
		t.Fatal("incorrect uninstall")
	}
}

// TestHermesAndOpenClawProfiles: Hermes guarda sus perfiles dentro de la carpeta principal
// (profiles/<nombre>) y OpenClaw al lado (~/.openclaw-<nombre>); cada uno con su archivo de
// configuración, y las variables mueven la principal.
func TestHermesAndOpenClawProfiles(t *testing.T) {
	env, _ := testEnvironment(t)
	at := func(parts ...string) string { return filepath.Join(append([]string{env.userHome}, parts...)...) }
	touch(t, at(".hermes", "profiles", "coder", "config.yaml"), "")
	touch(t, at(".hermes", "profiles", "empty", "notes.txt"), "")
	touch(t, at(".openclaw-work", "openclaw.json"), "{}")
	touch(t, at(".openclaw-empty", "notes.txt"), "")
	if got := env.hermesProfiles(); !slices.Equal(got, []string{at(".hermes"), at(".hermes", "profiles", "coder")}) {
		t.Fatalf("hermes: %v", got)
	}
	// ~/.openclaw no existe: con otro perfil no se lista (profilesUnder)
	if got := env.openclawProfiles(); !slices.Equal(got, []string{at(".openclaw-work")}) {
		t.Fatalf("openclaw: %v", got)
	}
	if !clientDetected(env, clientNamed("Hermes Agent")) || !clientDetected(env, clientNamed("OpenClaw")) {
		t.Fatal("no detecta un perfil que no es el principal")
	}

	touch(t, at("hermes-home", "profiles", "ops", "config.yaml"), "")
	touch(t, at("state", "custom.json"), "{}")
	moved := withVars(env, map[string]string{
		"HERMES_HOME":          at("hermes-home"),
		"OPENCLAW_STATE_DIR":   at("state"),
		"OPENCLAW_CONFIG_PATH": at("state", "custom.json"),
	})
	if got := moved.hermesProfiles(); !slices.Equal(got, []string{at("hermes-home"), at("hermes-home", "profiles", "ops")}) {
		t.Fatalf("hermes movido: %v", got)
	}
	if got := moved.openclawProfiles(); !slices.Equal(got, []string{at("state"), at(".openclaw-work")}) {
		t.Fatalf("openclaw movido: %v", got)
	}
	if got := moved.openclawConfig(at("state")); got != at("state", "custom.json") {
		t.Fatalf("OPENCLAW_CONFIG_PATH: %s", got)
	}
}

// Un cliente con perfiles los informa en State y uno sin perfiles no: así una fila nueva con
// detector llega sola a la ventana.
func TestStateReportsProfilesOnlyForClientsThatHaveThem(t *testing.T) {
	env, _ := testEnvironment(t)
	state := currentState(env)
	for _, client := range clients {
		got := profilesOf(state, client.Name)
		if (client.profiles != nil) != (got != nil) {
			t.Errorf("%s: perfiles en State %v, detector %v", client.Name, got, client.profiles != nil)
		}
	}
}
