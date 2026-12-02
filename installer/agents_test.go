package main

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

const testBlock = "## Unicorn\nSearch by putting unicorn in front."

func TestAgentsBlockIsAddedOnceAndRemovedCleanly(t *testing.T) {
	file := filepath.Join(t.TempDir(), "AGENTS.md")
	original := "# Project\n\nOur rules.\n"
	if err := os.WriteFile(file, []byte(original), 0o644); err != nil {
		t.Fatal(err)
	}
	data, _ := os.ReadFile(file)
	once := withAgentsBlock(string(data), testBlock)
	twice := withAgentsBlock(once, testBlock)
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
	if err := os.WriteFile(file, []byte(withAgentsBlock("", testBlock)), 0o644); err != nil {
		t.Fatal(err)
	}
	if err := removeAgentsBlock(file); err != nil {
		t.Fatal(err)
	}
	if fileExists(file) {
		t.Error("un AGENTS.md que solo tenía el bloque se borra")
	}
}

// El bloque de AGENTS.md es el texto de la skill, sin frontmatter y con un título.
func TestAgentsBlockIsTheSkillText(t *testing.T) {
	skill, err := os.ReadFile(filepath.Join("..", "skills", "unicorn", "SKILL.md"))
	if err != nil {
		t.Fatal(err)
	}
	block := agentsBlock(string(skill))
	if !strings.HasPrefix(block, "## Unicorn\nPut `unicorn` in front of the usual tools") {
		t.Errorf("bloque inesperado:\n%s", block)
	}
	if strings.Contains(block, "name: unicorn") || strings.HasSuffix(block, "\n") {
		t.Errorf("el bloque no lleva frontmatter ni línea vacía final:\n%s", block)
	}
}
