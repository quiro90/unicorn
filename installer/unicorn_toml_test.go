package main

import (
	"errors"
	"io/fs"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"testing/fstest"

	"github.com/pelletier/go-toml/v2"
	"github.com/zalando/go-keyring"
)

func TestBraveFlag(t *testing.T) {
	if opts, err := parseOptions([]string{"--brave"}); err != nil || !opts.brave {
		t.Errorf("--brave: %+v (%v)", opts, err)
	}
	var usage usageError
	for _, removed := range []string{"--other-mcp", "--web", "--mcp-sources"} {
		if _, err := parseOptions([]string{removed, "yes"}); !errors.As(err, &usage) {
			t.Errorf("%s ya no existe: %v", removed, err)
		}
	}
}

func TestWithoutBraveOnlyTheLanguageIsWritten(t *testing.T) {
	home := t.TempDir()
	path, err := writeUnicornConfig(home, Plan{Lang: english})
	if err != nil || path != unicornConfigPath(home) {
		t.Fatalf("%q (%v)", path, err)
	}
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	var got map[string]any
	if err := toml.Unmarshal(data, &got); err != nil {
		t.Fatal(err)
	}
	ui, _ := got["ui"].(map[string]any)
	if ui["language"] != "en" || got["web"] != nil {
		t.Errorf("solo [ui] language = \"en\":\n%s", data)
	}
}

func TestBraveKeyIdKeepsTheRestOfUnicornToml(t *testing.T) {
	home := t.TempDir()
	existing := "[output]\ntotal_tokens = 900\n\n[web]\nlanguage = \"es\"\n\n[web.keys]\nother = \"OTHER_KEY\"\n"
	if err := os.WriteFile(unicornConfigPath(home), []byte(existing), 0o644); err != nil {
		t.Fatal(err)
	}
	if _, err := writeUnicornConfig(home, Plan{Brave: true, Lang: spanish}); err != nil {
		t.Fatal(err)
	}
	data, err := os.ReadFile(unicornConfigPath(home))
	if err != nil {
		t.Fatal(err)
	}
	var got struct {
		Output struct {
			TotalTokens int64 `toml:"total_tokens"`
		}
		Web struct {
			Language string
			Keys     map[string]string
		}
	}
	if err := toml.Unmarshal(data, &got); err != nil {
		t.Fatal(err)
	}
	if got.Output.TotalTokens != 900 || got.Web.Language != "es" || got.Web.Keys["other"] != "OTHER_KEY" {
		t.Errorf("se perdieron claves ajenas:\n%s", data)
	}
	if !strings.Contains(string(data), "[ui]\nlanguage = 'es'") {
		t.Errorf("falta el idioma:\n%s", data)
	}
	if got.Web.Keys["brave"] != braveKeyID || !strings.Contains(string(data), keysComment) {
		t.Errorf("falta la key de Brave o su comentario:\n%s", data)
	}
}

func TestSourcesSummary(t *testing.T) {
	const free = "web (wikipedia, stackoverflow, github, hackernews, arxiv, crates, npm, pypi, ddg)"
	if got := (Plan{}).sourcesSummary(); got != free {
		t.Errorf("sin Brave: %q", got)
	}
	if got := (Plan{Brave: true}).sourcesSummary(); got != free+" · Brave ✓" {
		t.Errorf("con Brave: %q", got)
	}
}

// runInstall ejecuta el instalador completo con la skill real, en modo --yes
// y solo con la skill de Claude Code, y devuelve lo que mostró.
func runInstall(t *testing.T, env environment, project string, extra ...string) string {
	t.Helper()
	skill, err := os.ReadFile(filepath.Join("..", "skills", "unicorn", "SKILL.md"))
	if err != nil {
		t.Fatal(err)
	}
	env.payload = fstest.MapFS{binaryName(): {Data: []byte("binario")}, skillFileName: {Data: skill}}
	args := append([]string{"--yes", "--plain", "--clients", "Claude Code", "--components", "skill", "--project", project}, extra...)
	var out strings.Builder
	if err := run(args, strings.NewReader(""), &out, env); err != nil {
		t.Fatal(err)
	}
	return out.String()
}

// TestBraveKeyOnlyGoesToTheStore comprueba que la key va al almacén, que unicorn.toml solo
// guarda su id y que el valor no aparece en ningún archivo ni en la salida.
func TestBraveKeyOnlyGoesToTheStore(t *testing.T) {
	const braveSecret = "BSA-super-secret-value-42"
	env, _ := testEnvironment(t)
	env = withVars(env, map[string]string{braveKeyID: braveSecret})
	project := t.TempDir()
	out := runInstall(t, env, project, "--brave")

	if got, err := keyring.Get(keyringService, braveKeyID); err != nil || got != braveSecret {
		t.Fatalf("la key no está en el almacén: %q, %v", got, err)
	}
	if cfg := mcpRead(t, unicornConfigPath(env.home)); !strings.Contains(cfg, "brave = '"+braveKeyID+"'") {
		t.Errorf("unicorn.toml:\n%s", cfg)
	}
	if !strings.Contains(out, "Brave ✓") {
		t.Errorf("Brave debe figurar en el resumen:\n%s", out)
	}
	assertNoFileContains(t, braveSecret, env.home, env.userHome, project)
	if strings.Contains(out, braveSecret) {
		t.Error("la salida no debe mostrar la key")
	}

	if err := uninstall(env, &recordingUI{}, true); err != nil {
		t.Fatal(err)
	}
	if keyStored(braveKeyID) || fileExists(unicornConfigPath(env.home)) {
		t.Error("la desinstalación debía borrar la key del almacén y unicorn.toml")
	}
}

func TestBraveWithYesNeedsTheVariable(t *testing.T) {
	env, _ := testEnvironment(t)
	err := run([]string{"--yes", "--plain", "--brave", "--project", t.TempDir()}, strings.NewReader(""), &strings.Builder{}, env)
	var usage usageError
	if !errors.As(err, &usage) || !strings.Contains(err.Error(), braveKeyID) {
		t.Errorf("se esperaba un error de uso que nombre %s: %v", braveKeyID, err)
	}
}

// TestBraveWizardAsksForTheKey: con todo lo demás por flags, el asistente pregunta por
// Brave (sí) y por la key.
func TestBraveWizardAsksForTheKey(t *testing.T) {
	const braveSecret = "typed-key-777"
	env, _ := testEnvironment(t)
	project := t.TempDir()
	input := "s\n" + braveSecret + "\nn\ns\n" // Brave, key, AGENTS.md y confirmación
	args := []string{"--plain", "--lang", "es", "--scope", "project", "--project", project, "--clients", "Zed", "--components", "mcp", "--engine", "none"}
	if err := run(args, strings.NewReader(input), &strings.Builder{}, env); err != nil {
		t.Fatal(err)
	}
	if got, _ := keyring.Get(keyringService, braveKeyID); got != braveSecret {
		t.Errorf("la key tipeada no llegó al almacén: %q", got)
	}
	assertNoFileContains(t, braveSecret, env.home, env.userHome, project)
}

func TestMissingStoreWarnsAndWritesNoKey(t *testing.T) {
	const braveSecret = "no-store-key-1"
	env, _ := testEnvironment(t)
	keyring.MockInitWithError(errors.New("sin almacén"))
	ui := &recordingUI{}
	plan := Plan{Lang: spanish, Scope: scopeUser, Engine: engineNone, Brave: true, BraveKey: braveSecret}
	if err := install(plan, env, ui); err != nil {
		t.Fatal(err)
	}
	if !ui.contains("variable de entorno " + braveKeyID) {
		t.Errorf("falta el aviso: %v", ui.messages)
	}
	assertNoFileContains(t, braveSecret, env.home, env.userHome)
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
				t.Errorf("%s contiene el valor de la key", path)
			}
			return nil
		})
		if err != nil {
			t.Fatal(err)
		}
	}
}
