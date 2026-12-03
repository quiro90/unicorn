package main

import (
	"errors"
	"io/fs"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"testing/fstest"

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
	if got := strings.Join(names, ","); got != "brave-answers,gemini,perplexity,openai,grok,brave,perplexity-search" {
		t.Errorf("orden de los proveedores: %s", got)
	}
}

func TestWebSummary(t *testing.T) {
	gemini, _ := providerNamed("gemini")
	brave, _ := providerNamed("brave")
	plan := Plan{Lang: spanish, Providers: []choice{{provider: gemini}, {provider: brave}}}
	want := "WSM (DuckDuckGo, Wikipedia, Stack Overflow, Hacker News) · respuesta: Google Gemini · búsqueda: Brave Search"
	if got := plan.webSummary(spanish.text); got != want {
		t.Errorf("resumen web:\n%s\n%s", got, want)
	}
}

// runInstall ejecuta el instalador completo con la skill real en modo --yes, solo con Claude
// Code, y devuelve lo que mostró.
func runInstall(t *testing.T, env environment, extra ...string) string {
	t.Helper()
	skill, err := os.ReadFile(filepath.Join("..", "skills", "unicorn", "SKILL.md"))
	if err != nil {
		t.Fatal(err)
	}
	env.payload = fstest.MapFS{binaryName(): {Data: []byte("binario")}, skillFileName: {Data: skill}}
	args := append([]string{"--yes", "--plain", "--clients", "Claude Code"}, extra...)
	var out strings.Builder
	if err := run(args, strings.NewReader(""), &out, env); err != nil {
		t.Fatal(err)
	}
	return out.String()
}

// TestKeysOnlyGoToTheStore: cada clave va al almacén bajo su id, ningún archivo ni la salida
// muestran el valor, y desinstalar las borra.
func TestKeysOnlyGoToTheStore(t *testing.T) {
	const geminiSecret, braveSecret = "AIza-super-secret-1", "BSA-super-secret-2"
	env, _ := testEnvironment(t)
	env = withVars(env, map[string]string{"UNICORN_KEY_GEMINI": geminiSecret, "UNICORN_KEY_BRAVE": braveSecret})
	out := runInstall(t, env, "--answers", "gemini", "--search", "brave")

	for id, want := range map[string]string{"UNICORN_KEY_GEMINI": geminiSecret, "UNICORN_KEY_BRAVE": braveSecret} {
		if got, err := keyring.Get(keyringService, id); err != nil || got != want {
			t.Fatalf("%s no está en el almacén: %v", id, err)
		}
	}
	if !strings.Contains(out, "respuesta: Google Gemini · búsqueda: Brave Search") {
		t.Errorf("las API deben figurar en el resumen:\n%s", out)
	}
	for _, secret := range []string{geminiSecret, braveSecret} {
		assertNoFileContains(t, secret, env.home, env.userHome)
		if strings.Contains(out, secret) {
			t.Error("la salida no debe mostrar la clave")
		}
	}
	if err := uninstall(env, &recordingUI{}, true); err != nil {
		t.Fatal(err)
	}
	if keyStored("UNICORN_KEY_GEMINI") || keyStored("UNICORN_KEY_BRAVE") {
		t.Error("la desinstalación debía borrar las claves")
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

func TestProviderWithYesNeedsTheVariable(t *testing.T) {
	env, _ := testEnvironment(t)
	err := run([]string{"--yes", "--plain", "--answers", "grok"}, strings.NewReader(""), &strings.Builder{}, env)
	var usage usageError
	if !errors.As(err, &usage) || !strings.Contains(err.Error(), "UNICORN_KEY_GROK") {
		t.Errorf("se esperaba un error de uso que nombre UNICORN_KEY_GROK: %v", err)
	}
}

// TestWizardReusesTheBraveKey: el asistente pide la clave de Brave Answers y, en la etapa de
// búsqueda, Enter reutiliza esa misma clave para Brave Search (copiada bajo su id).
func TestWizardReusesTheBraveKey(t *testing.T) {
	const secret = "typed-key-777"
	env, _ := testEnvironment(t)
	// Brave Answers (1) y su clave; Brave Search (1) y Enter para reutilizar; confirmación
	input := "1\n" + secret + "\n1\n\ns\n"
	args := []string{"--plain", "--lang", "es", "--clients", "Zed"}
	var out strings.Builder
	if err := run(args, strings.NewReader(input), &out, env); err != nil {
		t.Fatalf("%v\n%s", err, out.String())
	}
	if readKey("UNICORN_KEY_BRAVE_ANSWERS") != secret || readKey("UNICORN_KEY_BRAVE") != secret {
		t.Errorf("la clave no llegó a las dos entradas:\n%s", out.String())
	}
	if !strings.Contains(out.String(), "Enter reutiliza la de Brave Answers") {
		t.Errorf("falta la oferta de reutilizar:\n%s", out.String())
	}
	assertNoFileContains(t, secret, env.home, env.userHome)
}

func TestMissingStoreWarnsAndWritesNoKey(t *testing.T) {
	const secret = "no-store-key-1"
	env, _ := testEnvironment(t)
	keyring.MockInitWithError(errors.New("sin almacén"))
	ui := &recordingUI{}
	openai, _ := providerNamed("openai")
	plan := Plan{Lang: spanish, Providers: []choice{{provider: openai, key: secret}}}
	if err := install(plan, env, ui); err != nil {
		t.Fatal(err)
	}
	if !ui.contains("variable de entorno UNICORN_KEY_OPENAI") {
		t.Errorf("falta el aviso: %v", ui.messages)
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
