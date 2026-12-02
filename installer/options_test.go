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
		"idioma":       {"--lang", "fr"},
		"alcance":      {"--scope", "global"},
		"motor":        {"--engine", "gpt"},
		"componente":   {"--components", "skill,otro"},
		"cliente":      {"--clients", "Claude Code,Nadie"},
		"proyecto":     {"--project", ""},
		"rerank":       {"--engine", "potion", "--rerank"},
		"flag":         {"--nope"},
		"posicionales": {"sobra"},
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
		"--lang", "en", "--scope", "user", "--project", "x", "--clients", "claude code, Cursor",
		"--components", "mcp", "--engine", "qwen", "--rerank", "--yes", "--plain",
	})
	if err != nil {
		t.Fatal(err)
	}
	if opts.lang != english || opts.scope != scopeUser || len(opts.clients) != 2 ||
		opts.skill || !opts.mcp || !opts.componentsSet || opts.engine != engineQwen ||
		!opts.rerank || !opts.yes || !opts.plain {
		t.Fatalf("opciones inesperadas: %+v", opts)
	}
}

func TestParseOptionsHelp(t *testing.T) {
	if _, err := parseOptions([]string{"--help"}); !errors.Is(err, errHelp) {
		t.Fatalf("se esperaba errHelp, hubo %v", err)
	}
}

func TestYesUsesDefaults(t *testing.T) {
	env, _ := testEnvironment(t)
	project := t.TempDir()
	opts, err := parseOptions([]string{"--yes", "--project", project})
	if err != nil {
		t.Fatal(err)
	}
	menu, _ := newTerminal(strings.NewReader(""), &strings.Builder{}, opts.lang, true)
	plan, err := buildPlan(opts, &menu, env)
	if err != nil {
		t.Fatal(err)
	}
	if plan.Scope != scopeProject || plan.Project != project || !plan.Skill || !plan.MCP ||
		plan.Engine != enginePotion || plan.Rerank {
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
	if len(got) != 2 || got[0].Name != "Cursor" || got[1].Name != "Gemini CLI" {
		t.Fatalf("clientes detectados inesperados: %+v", got)
	}
}
