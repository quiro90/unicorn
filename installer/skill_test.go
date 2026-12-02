package main

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
	"testing/fstest"
)

const testSkill = "---\nname: unicorn\ndescription: test\n---\n\nSearch by putting unicorn in front.\nSecond line.\n"

func TestSkillBodyDropsTheFrontmatter(t *testing.T) {
	if got := skillBody(testSkill); got != "Search by putting unicorn in front.\nSecond line.\n" {
		t.Errorf("cuerpo: %q", got)
	}
	if got := skillBody("no frontmatter\n"); got != "no frontmatter\n" {
		t.Errorf("sin frontmatter: %q", got)
	}
}

// TestRepoSkill comprueba la skill real de skills/unicorn/SKILL.md: corta, con frontmatter y
// con la superficie nueva (los comandos de siempre con `unicorn` delante).
func TestRepoSkill(t *testing.T) {
	data, err := os.ReadFile(filepath.Join("..", "skills", "unicorn", "SKILL.md"))
	if err != nil {
		t.Fatal(err)
	}
	skill := string(data)
	if !strings.HasPrefix(skill, "---\nname: unicorn\ndescription: ") {
		t.Errorf("frontmatter inesperado:\n%s", skill)
	}
	if lines := strings.Count(skillBody(skill), "\n"); lines > 40 {
		t.Errorf("la skill tiene %d líneas (máximo 40)", lines)
	}
	for _, want := range []string{"unicorn rg", "--words", "--weight", "unicorn web"} {
		if !strings.Contains(skill, want) {
			t.Errorf("la skill no menciona %q", want)
		}
	}
	assertAbsent(t, skill, "unicorn search", "unicorn read", "{{", "<!--")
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

func skillEnvironment(t *testing.T) environment {
	t.Helper()
	env, _ := testEnvironment(t)
	env.payload = fstest.MapFS{skillFileName: {Data: []byte(testSkill)}}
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
