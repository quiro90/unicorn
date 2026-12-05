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
	chosen := profiles{
		claude: []string{at(".claude"), at(".claude-work")},
		codex:  []string{at(".codex"), at(".codex-b")},
	}
	codexNote := [2]string{"Codex: aprueba el hook una vez con /hooks.", "Codex: approve the hook once with /hooks."}
	qoderNote := [2]string{"Qoder: reinicia el IDE para que lea los hooks.", "Qoder: restart the IDE so it loads the hooks."}
	devinDefault := at(".config", "devin", "config.json")

	base := map[string]clientTargets{
		codexName:        {skills: []string{at(".agents", "skills")}, hooks: []string{at(".codex", "hooks.json"), at(".codex-b", "hooks.json")}, note: codexNote},
		claudeCodeName:   {skills: []string{at(".claude", "skills"), at(".claude-work", "skills")}, hooks: []string{at(".claude", "settings.json"), at(".claude-work", "settings.json")}},
		"GitHub Copilot": {skills: []string{at(".copilot", "skills")}},
		"Cursor":         {skills: []string{at(".cursor", "skills")}},
		"OpenCode":       {skills: []string{at(".config", "opencode", "skills")}},
		"Qoder CLI":      {skills: []string{at(".qoder", "skills")}, hooks: []string{at(".qoder", "settings.json")}, note: qoderNote},
		"Gemini CLI":     {skills: []string{at(".gemini", "skills")}, hooks: []string{at(".gemini", "settings.json")}},
		"Antigravity":    {skills: []string{at(".gemini", "config", "skills")}},
		"Qwen Code":      {skills: []string{at(".qwen", "skills")}, hooks: []string{at(".qwen", "settings.json")}},
		"Cline":          {skills: []string{at(".cline", "skills")}},
		"Devin Local":    {hooks: []string{devinDefault}},
		"ADE":            {},
		"Zed":            {},
		"MiniMax Code":   {},
	}
	check(t, env, chosen, base)

	vars := t.TempDir()
	moved := withVars(env, map[string]string{
		"COPILOT_HOME":    filepath.Join(vars, "copilot"),
		"GEMINI_CLI_HOME": filepath.Join(vars, "gemini"),
		"QWEN_HOME":       filepath.Join(vars, "qwen"),
		"APPDATA":         filepath.Join(vars, "appdata"),
	})
	devinMoved := devinDefault
	if runtime.GOOS == "windows" {
		devinMoved = filepath.Join(vars, "appdata", "devin", "config.json")
	}
	withEnv := map[string]clientTargets{}
	for name, want := range base {
		withEnv[name] = want
	}
	withEnv["GitHub Copilot"] = clientTargets{skills: []string{filepath.Join(vars, "copilot", "skills")}}
	withEnv["Gemini CLI"] = clientTargets{skills: []string{filepath.Join(vars, "gemini", ".gemini", "skills")}, hooks: []string{filepath.Join(vars, "gemini", ".gemini", "settings.json")}}
	withEnv["Qwen Code"] = clientTargets{skills: []string{filepath.Join(vars, "qwen", "skills")}, hooks: []string{filepath.Join(vars, "qwen", "settings.json")}}
	withEnv["Devin Local"] = clientTargets{hooks: []string{devinMoved}}
	check(t, moved, chosen, withEnv)
}

func check(t *testing.T, env environment, chosen profiles, want map[string]clientTargets) {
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
			hooks:  hookPaths(env, client, chosen),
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

// hookPaths son los archivos de hooks del cliente (nil si no recibe hook).
func hookPaths(env environment, client Client, chosen profiles) []string {
	var out []string
	for _, target := range env.userHookFiles(client, chosen) {
		out = append(out, target.path)
	}
	return out
}

func hookNoteFor(client Client, lang language) string { return client.hookNote(lang) }
