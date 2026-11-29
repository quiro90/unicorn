package main

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
	"testing/fstest"
)

const testSkillTemplate = `---
name: unicorn
---
Common line.
- No engine. <!-- engine: none -->
- Local ` + "`potion`" + ` engine. <!-- engine: potion -->
- Local ` + "`qwen`" + ` engine. <!-- engine: qwen -->
- Always. <!-- engine: any -->
`

func mustRender(t *testing.T, engine Engine) string {
	t.Helper()
	out, err := renderSkill(testSkillTemplate, Plan{Engine: engine})
	if err != nil {
		t.Fatal(err)
	}
	return out
}

func assertAbsent(t *testing.T, text string, words ...string) {
	t.Helper()
	lower := strings.ToLower(text)
	for _, word := range words {
		if strings.Contains(lower, word) {
			t.Errorf("el texto no debería contener %q:\n%s", word, text)
		}
	}
}

func TestRenderSkillNone(t *testing.T) {
	out := mustRender(t, engineNone)
	assertAbsent(t, out, "semantic", "hybrid", "potion", "qwen", "engine:")
	if !strings.Contains(out, "- No engine.\n") || !strings.Contains(out, "- Always.\n") {
		t.Errorf("faltan líneas esperadas:\n%s", out)
	}
}

func TestRenderSkillPotion(t *testing.T) {
	assertAbsent(t, mustRender(t, enginePotion), "qwen", "rerank", "engine:")
}

func TestRenderSkillQwen(t *testing.T) {
	assertAbsent(t, mustRender(t, engineQwen), "potion", "engine:")
}

func TestRenderSkillUnknownMarker(t *testing.T) {
	if _, err := renderSkill("line <!-- engine: other -->\n", Plan{Engine: engineNone}); err == nil {
		t.Error("se esperaba un error con un marcador desconocido")
	}
}

func TestRenderSkillSources(t *testing.T) {
	const template = "Common.\n" +
		"- Web: {{web_sources}}. <!-- engine: any -->\n" +
		"- Web again: {{web_sources}}.\n" +
		"- MCP. <!-- sources: mcp -->\n"
	render := func(plan Plan) string {
		out, err := renderSkill(template, plan)
		if err != nil {
			t.Fatal(err)
		}
		return out
	}

	free := strings.Join(freeWebSources, ", ")
	base := "Common.\n- Web: " + free + ".\n- Web again: " + free + ".\n"
	if got := render(Plan{}); got != base {
		t.Errorf("sin extras:\n%s", got)
	}
	if got, want := render(Plan{Brave: true, OtherMCP: true}), strings.ReplaceAll(base, free, free+", brave")+"- MCP.\n"; got != want {
		t.Errorf("con Brave y otros MCP:\n%s", got)
	}
	if _, err := renderSkill("line <!-- sources: other -->\n", Plan{}); err == nil {
		t.Error("se esperaba un error con un marcador de fuentes desconocido")
	}
}

// TestRepoSkillTemplate comprueba la plantilla real de skills/unicorn/SKILL.md
// con cada motor y cada combinación de otros MCP y Brave.
func TestRepoSkillTemplate(t *testing.T) {
	template, err := os.ReadFile(filepath.Join("..", "skills", "unicorn", "SKILL.md"))
	if err != nil {
		t.Fatal(err)
	}
	combos := map[string]Plan{
		"sin extras": {},
		"solo MCP":   {OtherMCP: true},
		"solo Brave": {Brave: true},
		"todo":       {OtherMCP: true, Brave: true},
	}
	for _, engine := range []Engine{engineNone, enginePotion, engineQwen} {
		for name, plan := range combos {
			plan.Engine = engine
			out, err := renderSkill(string(template), plan)
			if err != nil {
				t.Fatal(err)
			}
			if lines := strings.Count(out, "\n"); lines > 25 {
				t.Errorf("la skill para %s, %s tiene %d líneas (máximo 25)", engine, name, lines)
			}
			assertAbsent(t, out, "{{", "<!--")
			switch engine {
			case engineNone:
				assertAbsent(t, out, "semantic", "hybrid", "potion", "qwen")
			case enginePotion:
				assertAbsent(t, out, "qwen", "rerank")
			case engineQwen:
				assertAbsent(t, out, "potion")
			}
			if !strings.Contains(out, "wikipedia, stackoverflow") || !strings.Contains(out, "ddg") {
				t.Errorf("%s, %s: faltan las fuentes web gratuitas:\n%s", engine, name, out)
			}
			if got := strings.Contains(out, "brave"); got != plan.Brave {
				t.Errorf("%s, %s: brave en la skill = %v, se esperaba %v", engine, name, got, plan.Brave)
			}
			if got := strings.Contains(out, "MCP sources"); got != plan.OtherMCP {
				t.Errorf("%s, %s: línea de MCP = %v, se esperaba %v", engine, name, got, plan.OtherMCP)
			}
		}
	}
}

func skillEnvironment(t *testing.T) environment {
	t.Helper()
	env, _ := testEnvironment(t)
	env.payload = fstest.MapFS{skillTemplateName: {Data: []byte(testSkillTemplate)}}
	return env
}

func clientNamed(name string) Client { return clients[indexOfClient(name)] }

func TestInstallSkillsDeduplicatesSharedFolder(t *testing.T) {
	env := skillEnvironment(t)
	project := t.TempDir()
	plan := Plan{
		Scope: scopeProject, Project: project, Skill: true, Engine: engineNone,
		Clients: []Client{clientNamed("Codex"), clientNamed("Antigravity"), clientNamed("Zed")},
	}
	ui := &recordingUI{}
	if err := installSkills(plan, env, ui); err != nil {
		t.Fatal(err)
	}
	if len(ui.messages) != 1 {
		t.Errorf("se esperaba una sola escritura en .agents/skills: %v", ui.messages)
	}
	if !fileExists(filepath.Join(project, ".agents", "skills", "unicorn", "SKILL.md")) {
		t.Error("falta .agents/skills/unicorn/SKILL.md")
	}
}

func TestInstallSkillsPreservesOtherSkills(t *testing.T) {
	env := skillEnvironment(t)
	project := t.TempDir()
	other := filepath.Join(project, ".claude", "skills", "other", "SKILL.md")
	if err := os.MkdirAll(filepath.Dir(other), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(other, []byte("otra skill"), 0o644); err != nil {
		t.Fatal(err)
	}
	plan := Plan{Scope: scopeProject, Project: project, Skill: true, Engine: engineQwen, Clients: []Client{clientNamed("Claude Code")}}
	for range 2 { // la reinstalación reemplaza SKILL.md
		if err := installSkills(plan, env, &recordingUI{}); err != nil {
			t.Fatal(err)
		}
	}
	if data, err := os.ReadFile(other); err != nil || string(data) != "otra skill" {
		t.Errorf("la otra skill cambió: %q, %v", data, err)
	}
}

func TestInstallSkillsUserScope(t *testing.T) {
	env := skillEnvironment(t)
	plan := Plan{Scope: scopeUser, Skill: true, Engine: engineNone, Clients: []Client{clientNamed("Claude Code"), clientNamed("Zed")}}
	plan.ClaudeProfiles = env.claudeProfiles()
	ui := &recordingUI{}
	if err := installSkills(plan, env, ui); err != nil {
		t.Fatal(err)
	}
	if !fileExists(filepath.Join(env.userHome, ".claude", "skills", "unicorn", "SKILL.md")) {
		t.Error("falta la skill de usuario de Claude Code")
	}
	if !ui.contains("Zed") {
		t.Errorf("se esperaba un aviso por Zed: %v", ui.messages)
	}
}

func TestInstallSkillsDisabled(t *testing.T) {
	env := skillEnvironment(t)
	project := t.TempDir()
	plan := Plan{Scope: scopeProject, Project: project, Engine: engineNone, Clients: []Client{clientNamed("Claude Code")}}
	if err := installSkills(plan, env, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	if fileExists(filepath.Join(project, ".claude", "skills", "unicorn", "SKILL.md")) {
		t.Error("no debería instalar la skill con Skill desactivado")
	}
}
