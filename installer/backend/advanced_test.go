package main

import (
	"errors"
	"os"
	"strings"
	"testing"
)

// Un catálogo chico como el de `unicorn settings`.
const advancedCatalog = `[
 {"key":"output.max_candidates","tab":"search","group":"output","unit":"results","kind":"int","min":1,"max":30,"default":10,"value":10},
 {"key":"search.docs_weight","tab":"search","group":"noise","unit":"weight","kind":"float","min":0.1,"max":1,"default":0.75,"value":0.75},
 {"key":"search.exclude","tab":"search","group":"exclude","unit":"globs","kind":"globs","min":0,"max":50,"default":[],"value":[]}
]`

// advancedService responde el catálogo y valida como Rust: rechaza max_candidates = 0.
func advancedService(t *testing.T) (*ManagerService, string, *[]string) {
	t.Helper()
	env, _ := testEnvironment(t)
	var checked []string
	env.cli = cliRunner{run: func(_ string, args ...string) ([]byte, error) {
		if len(args) == 1 && args[0] == "settings" {
			return []byte(advancedCatalog), nil
		}
		if len(args) == 3 && args[1] == "--check" {
			data, err := os.ReadFile(args[2])
			if err != nil {
				return nil, err
			}
			checked = append(checked, string(data))
			if strings.Contains(string(data), "max_candidates = 0") {
				return nil, errors.New("error: output.max_candidates must be between 1 and 30\n")
			}
			return nil, nil
		}
		return nil, errors.New("unexpected " + strings.Join(args, " "))
	}}
	s := newManagerService(env, func(string, any) {})
	path := unicornConfigPath(env.home)
	if err := os.WriteFile(path, []byte("[ui]\nlanguage = 'es'\n[memory]\nrelations_mb = 512\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	return s, path, &checked
}

func TestAdvancedSettingsDecodeTheCatalog(t *testing.T) {
	s, _, _ := advancedService(t)
	items, err := s.AdvancedSettings()
	if err != nil {
		t.Fatal(err)
	}
	if len(items) != 3 || items[0].Key != "output.max_candidates" || items[0].Max != 30 || items[2].Kind != "globs" {
		t.Fatalf("%+v", items)
	}
}

func TestSetAdvancedWritesTypedValuesAndKeepsTheRest(t *testing.T) {
	s, path, checked := advancedService(t)
	err := s.SetAdvanced(map[string]any{
		"output.max_candidates": float64(5), // así llega un número desde la ventana
		"search.docs_weight":    0.4,
		"search.exclude":        []any{"dist/", "*.min.js"},
	})
	if err != nil {
		t.Fatal(err)
	}
	text := readText(t, path)
	for _, want := range []string{"max_candidates = 5\n", "docs_weight = 0.4", "relations_mb = 512", "language = 'es'", "dist/"} {
		if !strings.Contains(text, want) {
			t.Fatalf("falta %q en\n%s", want, text)
		}
	}
	if len(*checked) != 1 || (*checked)[0] != text {
		t.Fatalf("lo validado no es lo escrito: %v", *checked)
	}
	if fileExists(path + ".check") {
		t.Fatal("quedó el archivo de validación")
	}
}

func TestSetAdvancedDoesNotWriteWhatRustRejects(t *testing.T) {
	s, path, _ := advancedService(t)
	before := readText(t, path)
	err := s.SetAdvanced(map[string]any{"output.max_candidates": float64(0)})
	if err == nil || !strings.Contains(err.Error(), "between 1 and 30") || strings.HasPrefix(err.Error(), "error:") {
		t.Fatalf("error %v", err)
	}
	if readText(t, path) != before || fileExists(path+".check") {
		t.Fatal("el archivo cambió")
	}
	for _, bad := range []map[string]any{
		{"sessions.enabled": true},     // fuera del catálogo
		{"output.max_candidates": 2.5}, // entero con decimales
		{"search.exclude": "dist/"},    // no es lista
	} {
		if s.SetAdvanced(bad) == nil {
			t.Fatalf("aceptó %v", bad)
		}
	}
}

func TestResetAdvancedRemovesKeysAndEmptySections(t *testing.T) {
	s, path, _ := advancedService(t)
	if err := s.SetAdvanced(map[string]any{"output.max_candidates": float64(5), "search.docs_weight": 0.4}); err != nil {
		t.Fatal(err)
	}
	if err := s.ResetAdvanced([]string{"output.max_candidates"}); err != nil {
		t.Fatal(err)
	}
	text := readText(t, path)
	if strings.Contains(text, "max_candidates") || strings.Contains(text, "[output]") || !strings.Contains(text, "docs_weight") {
		t.Fatalf("unicorn.toml:\n%s", text)
	}
	if err := s.ResetAdvanced(nil); err != nil {
		t.Fatal(err)
	}
	text = readText(t, path)
	if strings.Contains(text, "[search]") || !strings.Contains(text, "relations_mb = 512") {
		t.Fatalf("unicorn.toml:\n%s", text)
	}
}

func TestChangingWebLogLimitTrimsStoredLogs(t *testing.T) {
	s, _, _ := advancedService(t)
	var trimmed int
	s.env.cli.run = func(_ string, args ...string) ([]byte, error) {
		switch strings.Join(args, " ") {
		case "settings":
			return []byte(`[{"key":"web.log_limit","tab":"web","group":"web","unit":"entries","kind":"int","min":0,"max":500,"step":1,"default":50,"value":50}]`), nil
		case "apis --log-trim":
			trimmed++
			return nil, nil
		default:
			if len(args) == 3 && args[0] == "settings" && args[1] == "--check" {
				return nil, nil
			}
			return nil, errors.New("unexpected " + strings.Join(args, " "))
		}
	}
	if err := s.SetAdvanced(map[string]any{"web.log_limit": float64(10)}); err != nil {
		t.Fatal(err)
	}
	if err := s.ResetAdvanced([]string{"web.log_limit"}); err != nil {
		t.Fatal(err)
	}
	if trimmed != 2 {
		t.Fatalf("esperaba 2 recortes, hubo %d", trimmed)
	}
}
