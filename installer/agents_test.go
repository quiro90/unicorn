package main

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestAgentsBlockIsAddedOnceAndRemovedCleanly(t *testing.T) {
	file := filepath.Join(t.TempDir(), "AGENTS.md")
	original := "# Project\n\nOur rules.\n"
	if err := os.WriteFile(file, []byte(original), 0o644); err != nil {
		t.Fatal(err)
	}
	data, _ := os.ReadFile(file)
	once := withAgentsBlock(string(data))
	twice := withAgentsBlock(once)
	if once != twice {
		t.Errorf("reinstalar debe dejar un solo bloque:\n%s", twice)
	}
	if !strings.HasPrefix(once, original) || strings.Count(once, agentsStart) != 1 {
		t.Errorf("el bloque va al final sin tocar lo demás:\n%s", once)
	}
	if err := os.WriteFile(file, []byte(once), 0o644); err != nil {
		t.Fatal(err)
	}
	if err := removeAgentsBlock(file); err != nil {
		t.Fatal(err)
	}
	if got, _ := os.ReadFile(file); string(got) != original {
		t.Errorf("al desinstalar queda el archivo original, quedó:\n%q", got)
	}
}

func TestAgentsFileCreatedOnlyForTheBlockIsDeleted(t *testing.T) {
	file := filepath.Join(t.TempDir(), "AGENTS.md")
	if err := os.WriteFile(file, []byte(withAgentsBlock("")), 0o644); err != nil {
		t.Fatal(err)
	}
	if err := removeAgentsBlock(file); err != nil {
		t.Fatal(err)
	}
	if fileExists(file) {
		t.Error("un AGENTS.md que solo tenía el bloque se borra")
	}
}

// El bloque de AGENTS.md y la skill dicen las mismas reglas: flujo con read, parada,
// vacíos y débiles. Ver también el test de las instrucciones del MCP (mcp.rs).
func TestAgentsBlockAndSkillShareTheRules(t *testing.T) {
	skill, err := os.ReadFile(filepath.Join("..", "skills", "unicorn", "SKILL.md"))
	if err != nil {
		t.Fatal(err)
	}
	if lines := strings.Count(agentsBlock, "\n") + 1; lines > 5 {
		t.Errorf("el bloque de AGENTS.md tiene %d líneas (máximo 5)", lines)
	}
	for _, rule := range []string{"unicorn read", "Stop", "EMPTY", "WEAK", "def", "refs"} {
		for name, text := range map[string]string{"AGENTS.md": agentsBlock, "skill": string(skill)} {
			if !strings.Contains(text, rule) {
				t.Errorf("%s no nombra %q", name, rule)
			}
		}
	}
}
