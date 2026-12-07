package main

import (
	"errors"
	"io/fs"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/zalando/go-keyring"
)

func TestProvidersTable(t *testing.T) {
	answers, search := providersOf(stageAnswer), providersOf(stageSearch)
	var names []string
	for _, p := range append(answers, search...) {
		names = append(names, p.name)
		if !strings.HasPrefix(p.keyID, "UNICORN_KEY_") || !strings.HasPrefix(p.url, "https://") || p.helpES == "" || p.helpEN == "" {
			t.Errorf("%s incompleto: %+v", p.name, p)
		}
	}
	if got := strings.Join(names, ","); got != "brave-answers,gemini,perplexity,openai,grok,brave,tavily,exa,perplexity-search" {
		t.Errorf("orden de los proveedores: %s", got)
	}
}

// TestDeselectedProviderLosesItsKey: al modificar sin un proveedor, su clave se borra; la
// del que sigue elegido sin clave nueva se conserva.
func TestDeselectedProviderLosesItsKey(t *testing.T) {
	env, _ := testEnvironment(t)
	for _, id := range []string{"UNICORN_KEY_GEMINI", "UNICORN_KEY_OPENAI"} {
		if err := storeKey(id, "vieja"); err != nil {
			t.Fatal(err)
		}
	}
	gemini, _ := providerNamed("gemini")
	if err := install(Plan{Lang: spanish, Providers: []choice{{provider: gemini}}}, env, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	if readKey("UNICORN_KEY_GEMINI") != "vieja" || keyStored("UNICORN_KEY_OPENAI") {
		t.Error("Gemini conserva su clave y OpenAI pierde la suya")
	}
}

func TestMissingStoreFailsAndWritesNoKey(t *testing.T) {
	const secret = "no-store-key-1"
	env, _ := testEnvironment(t)
	keyring.MockInitWithError(errors.New("sin almacén"))
	ui := &recordingUI{}
	openai, _ := providerNamed("openai")
	plan := Plan{Lang: spanish, Providers: []choice{{provider: openai, key: secret}}}
	if err := install(plan, env, ui); err == nil || !strings.Contains(err.Error(), "pendiente") || strings.Contains(err.Error(), secret) {
		t.Fatalf("se esperaba un error sin la clave: %v", err)
	}
	assertNoFileContains(t, secret, env.home, env.userHome)
}

// assertNoFileContains falla si algún archivo bajo las carpetas contiene value.
func assertNoFileContains(t *testing.T, value string, dirs ...string) {
	t.Helper()
	for _, dir := range dirs {
		err := filepath.WalkDir(dir, func(path string, entry fs.DirEntry, err error) error {
			if err != nil || entry.IsDir() {
				return err
			}
			if data, err := os.ReadFile(path); err == nil && strings.Contains(string(data), value) {
				t.Errorf("%s contiene el valor de la clave", path)
			}
			return nil
		})
		if err != nil {
			t.Fatal(err)
		}
	}
}
