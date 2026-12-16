package main

import (
	"errors"
	"slices"
	"strings"
	"testing"
)

// El rango lo decide Rust: Go manda el candidato y, si lo rechaza, el archivo queda como estaba.
func TestBudgetIsSavedOnlyIfTheCLIAcceptsIt(t *testing.T) {
	const text = "propia = 1\n[sessions]\nenabled = true\nmodel = '/m.gguf'\n[sessions_cloud]\nenabled = true\n"
	const reason = "sessions.budget_mb must be between 300 and 3072"
	env, _ := testEnvironment(t)
	path := unicornConfigPath(env.home)
	writeText(t, path, text)
	var calls [][]string
	var candidate string
	var rejected error
	env.cli.run = func(_ string, args ...string) ([]byte, error) {
		calls = append(calls, args)
		candidate = readText(t, args[2])
		return nil, rejected
	}
	s := newManagerService(env, func(string, any) {})

	rejected = errors.New("error: " + reason + "\n")
	if err := s.SessionsSetBudget(299); err == nil || err.Error() != reason {
		t.Fatalf("error %v", err)
	}
	if readText(t, path) != text || fileExists(path+".check") {
		t.Fatal("un valor rechazado no cambia el archivo ni deja el candidato")
	}
	if !slices.Equal(calls[0], []string{"settings", "--check", path + ".check"}) || !strings.Contains(candidate, "budget_mb = 299") {
		t.Fatalf("llamada %q con\n%s", calls[0], candidate)
	}

	rejected = nil
	if err := s.SessionsSetBudget(700); err != nil {
		t.Fatal(err)
	}
	saved := readText(t, path)
	for _, want := range []string{"propia = 1", "budget_mb = 700", "model = '/m.gguf'", "[sessions_cloud]"} {
		if !strings.Contains(saved, want) {
			t.Errorf("falta %q en\n%s", want, saved)
		}
	}
}
