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
	data, err := os.ReadFile(filepath.Join("..", "..", "skills", "unicorn", "SKILL.md"))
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

// TestInstallSkillsForEveryClient: todos los clientes reciben la skill, tengan hook o no; una
// carpeta compartida se escribe una vez y Claude Code la recibe en cada perfil elegido.
func TestInstallSkillsForEveryClient(t *testing.T) {
	env := skillEnvironment(t)
	personal := filepath.Join(env.userHome, ".claude-personal")
	plan := Plan{
		Clients:  []Client{clientNamed("Claude Code"), clientNamed("Codex"), clientNamed("Cursor"), clientNamed("Zed"), clientNamed("Devin Local")},
		Profiles: chosenProfiles{claudeCodeName: {filepath.Join(env.userHome, ".claude"), personal}},
	}
	ui := &recordingUI{}
	files, err := installSkills(plan, env, ui)
	if err != nil {
		t.Fatal(err)
	}
	want := []string{
		filepath.Join(env.userHome, ".claude", "skills", "unicorn", "SKILL.md"),
		filepath.Join(personal, "skills", "unicorn", "SKILL.md"),
		filepath.Join(env.userHome, ".agents", "skills", "unicorn", "SKILL.md"),
		filepath.Join(env.userHome, ".cursor", "skills", "unicorn", "SKILL.md"),
		filepath.Join(env.userHome, ".config", "devin", "skills", "unicorn", "SKILL.md"),
	}
	if strings.Join(files, "\n") != strings.Join(want, "\n") {
		t.Fatalf("skills escritas:\n%s", strings.Join(files, "\n"))
	}
	for _, file := range want {
		if readText(t, file) != testSkill {
			t.Errorf("%s no es la skill", file)
		}
	}
	if ui.contains("Devin Local") || ui.contains("Zed") {
		t.Errorf("aviso inesperado de carpeta de skills: %v", ui.messages)
	}
}

// TestSharedSkillFolderFollowsEachClient: DAEX y Zed comparten ~/.agents/skills. Los dos quedan
// elegidos; desmarcar uno deja la skill al otro y desmarcar los dos la borra.
func TestSharedSkillFolderFollowsEachClient(t *testing.T) {
	service, _, _ := testService(t)
	shared := filepath.Join(service.env.userHome, ".agents", "skills", "unicorn", "SKILL.md")
	apply := func(clients ...string) {
		t.Helper()
		if _, err := service.Install(ApplyRequest{Language: "es", Clients: append([]string{"Cursor"}, clients...)}); err != nil {
			t.Fatal(err)
		}
	}
	selected := func() []string {
		var out []string
		for _, c := range service.State().Clients {
			if c.Selected && c.Name != "Cursor" {
				out = append(out, c.Name)
			}
		}
		return out
	}

	apply("DAEX", "Zed")
	if got := strings.Join(selected(), ","); got != "DAEX,Zed" || !fileExists(shared) {
		t.Fatalf("los dos elegidos: %s", got)
	}
	apply("Zed")
	if got := strings.Join(selected(), ","); got != "Zed" || !fileExists(shared) {
		t.Fatalf("sin DAEX la skill sigue para Zed: %s", got)
	}
	apply()
	if got := selected(); len(got) != 0 || fileExists(shared) {
		t.Fatalf("sin ninguno la skill se borra: %v", got)
	}
}

func TestInstallSkillsKeepsOtherSkills(t *testing.T) {
	env := skillEnvironment(t)
	other := filepath.Join(env.userHome, ".cursor", "skills", "other", "SKILL.md")
	writeText(t, other, "otra")
	plan := Plan{Clients: []Client{clientNamed("Cursor")}}
	for range 2 {
		if _, err := installSkills(plan, env, &recordingUI{}); err != nil {
			t.Fatal(err)
		}
	}
	if readText(t, other) != "otra" {
		t.Error("se tocó otra skill")
	}
}

// skillBody es la skill sin su frontmatter (`---` … `---`).
func skillBody(skill string) string {
	rest, ok := strings.CutPrefix(skill, "---")
	if !ok {
		return skill
	}
	if _, body, ok := strings.Cut(rest, "\n---"); ok {
		return strings.TrimLeft(strings.TrimPrefix(body, "-"), "\r\n")
	}
	return skill
}
