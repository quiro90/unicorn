package main

import (
	"errors"
	"io/fs"
	"os"
	"path/filepath"
	"slices"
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

// TestAnUnreadableStoreNeverDeletesKeys sigue la secuencia de la revisión: el almacén falla al
// abrir (la ventana no ve el proveedor), se recupera y la persona aplica un cambio de agentes. La
// clave queda: solo se borra lo que llega en Remove.
func TestAnUnreadableStoreNeverDeletesKeys(t *testing.T) {
	service, _, _ := testService(t)
	if _, err := service.Install(ApplyRequest{Language: "es", Providers: []ProviderRequest{{Name: "gemini", Key: "g-1"}}}); err != nil {
		t.Fatal(err)
	}

	keyring.MockInitWithError(errors.New("almacén bloqueado"))
	state := service.State()
	if state.KeysError == "" || slices.ContainsFunc(state.Providers, func(p ProviderState) bool { return p.Configured }) {
		t.Fatalf("el estado debía avisar el error sin proveedores configurados: %q", state.KeysError)
	}
	stale := appliedRequest(state) // lo que armaría la ventana con ese estado
	if _, err := service.Apply(stale); err == nil || !strings.Contains(err.Error(), "almacén") {
		t.Fatalf("con el almacén caído no se aplica: %v", err)
	}

	keyring.MockInit() // se recupera (el mock arranca vacío: se vuelve a guardar la clave)
	if err := storeKey("UNICORN_KEY_GEMINI", "g-1"); err != nil {
		t.Fatal(err)
	}
	stale.Clients = []string{"Cursor"} // un cambio de agentes, con los proveedores del estado viejo
	if _, err := service.Apply(stale); err != nil {
		t.Fatal(err)
	}
	if savedKey(t, "UNICORN_KEY_GEMINI") != "g-1" {
		t.Fatal("se borró una clave que nadie quitó")
	}
}

func TestMissingStoreFailsAndWritesNoKey(t *testing.T) {
	const secret = "no-store-key-1"
	env, _ := testEnvironment(t)
	keyring.MockInitWithError(errors.New("sin almacén"))
	ui := &recordingUI{}
	openai, _ := providerNamed("openai")
	plan := Plan{Lang: spanish, Providers: []choice{{provider: openai, key: secret}}}
	if _, err := install(plan, env, ui); err == nil || !strings.Contains(err.Error(), "pendiente") || strings.Contains(err.Error(), secret) {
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
