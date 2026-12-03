package main

import (
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestParseOptionsRejectsInvalidFlags(t *testing.T) {
	cases := map[string][]string{
		"idioma":        {"--lang", "fr"},
		"cliente":       {"--clients", "Claude Code,Nadie"},
		"api":           {"--answers", "copilot"},
		"etapa cruzada": {"--search", "gemini"},
		"motor":         {"--engine", "potion"}, // ya no existe
		"alcance":       {"--scope", "user"},    // ya no existe
		"proyecto":      {"--project", "x"},     // ya no existe
		"brave":         {"--brave"},            // ahora es --search brave
		"flag":          {"--nope"},
		"posicionales":  {"sobra"},
	}
	for name, args := range cases {
		t.Run(name, func(t *testing.T) {
			_, err := parseOptions(args)
			var usage usageError
			if !errors.As(err, &usage) {
				t.Fatalf("se esperaba usageError, hubo %v", err)
			}
		})
	}
}

func TestParseOptionsAcceptsAllFlags(t *testing.T) {
	opts, err := parseOptions([]string{
		"--lang", "en", "--clients", "claude code, Cursor", "--answers", "gemini, brave-answers",
		"--search", "brave", "--no-path", "--yes", "--plain",
	})
	if err != nil {
		t.Fatal(err)
	}
	if opts.lang != english || len(opts.clients) != 2 || len(opts.search) != 1 ||
		!opts.noPath || !opts.yes || !opts.plain {
		t.Fatalf("opciones inesperadas: %+v", opts)
	}
	if opts.answers[0].name != "gemini" || opts.answers[1].name != "brave-answers" {
		t.Errorf("las API respetan el orden dado: %+v", opts.answers)
	}
	if none, err := parseOptions([]string{"--answers", ""}); err != nil || none.answers == nil || len(none.answers) != 0 {
		t.Errorf("--answers vacío es ninguna (no 'sin flag'): %+v (%v)", none.answers, err)
	}
}

func TestParseOptionsHelp(t *testing.T) {
	if _, err := parseOptions([]string{"--help"}); !errors.Is(err, errHelp) {
		t.Fatalf("se esperaba errHelp, hubo %v", err)
	}
}

func TestYesUsesDefaults(t *testing.T) {
	env, _ := testEnvironment(t)
	opts, err := parseOptions([]string{"--yes"})
	if err != nil {
		t.Fatal(err)
	}
	menu, _ := newTerminal(strings.NewReader(""), &strings.Builder{}, opts.lang, true)
	plan, err := buildPlan(opts, &menu, env)
	if err != nil {
		t.Fatal(err)
	}
	if plan.Modify || len(plan.Providers) != 0 || len(plan.ClaudeProfiles) != 1 {
		t.Fatalf("plan inesperado: %+v", plan)
	}
	if len(plan.Clients) != 1 || plan.Clients[0].Name != defaultClientName {
		t.Fatalf("sin clientes detectados se esperaba %s, hubo %+v", defaultClientName, plan.Clients)
	}
}

func TestDefaultClientsDetectsExistingFolders(t *testing.T) {
	base := t.TempDir()
	for _, folder := range []string{".cursor", ".gemini"} {
		if err := os.MkdirAll(filepath.Join(base, folder), 0o755); err != nil {
			t.Fatal(err)
		}
	}
	got := defaultClients(base)
	// .gemini es la carpeta de Gemini CLI y de Antigravity (.gemini/config/skills)
	if names := strings.Join(clientNamesOf(got), ","); names != "Cursor,Gemini CLI,Antigravity" {
		t.Fatalf("clientes detectados inesperados: %s", names)
	}
}
