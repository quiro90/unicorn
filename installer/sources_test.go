package main

import (
	"encoding/json"
	"errors"
	"io/fs"
	"os"
	"path/filepath"
	"reflect"
	"slices"
	"strings"
	"testing"
	"testing/fstest"

	"github.com/pelletier/go-toml/v2"
	"github.com/zalando/go-keyring"
)

const secret = "s3cret-token-123"

// claudeFixture es un ~/.claude.json con servidores locales (uno con un env
// secreto), uno remoto, uno apagado y la entrada de unicorn.
const claudeFixture = `{
  "mcpServers": {
    "jira": {"command": "jira-mcp", "args": ["--x"], "env": {"JIRA_TOKEN": "` + secret + `"}},
    "docs": {"type": "stdio", "command": "docs-mcp"},
    "remote": {"type": "http", "url": "https://x.test/mcp"},
    "off": {"command": "x", "disabled": true},
    "unicorn": {"command": "unicorn", "args": ["mcp"]}
  }
}`

// claudeFixtureWithProject suma a claudeFixture un servidor propio de project
// en projects.<ruta>.mcpServers, con la ruta como la guarda Claude Code.
func claudeFixtureWithProject(project string) string {
	entry, _ := json.Marshal(filepath.ToSlash(project))
	return strings.Replace(claudeFixture, `"mcpServers": {`, `"projects": {`+string(entry)+`: {"mcpServers": {"scoped": {"command": "s"}}}, "/otro": {"mcpServers": {"ajeno": {"command": "a"}}}}, "mcpServers": {`, 1)
}

func readSources(t *testing.T, home string) map[string]any {
	t.Helper()
	sources, err := readTOML(sourcesPath(home))
	if err != nil {
		t.Fatal(err)
	}
	return sources
}

func TestParseSourceFlags(t *testing.T) {
	opts, err := parseOptions([]string{"--other-mcp", "yes", "--brave"})
	if err != nil || opts.otherMCP == nil || !*opts.otherMCP || !opts.brave {
		t.Errorf("--other-mcp yes --brave: %+v (%v)", opts, err)
	}
	if opts, _ := parseOptions([]string{"--other-mcp", "no"}); opts.otherMCP == nil || *opts.otherMCP {
		t.Errorf("--other-mcp no: %+v", opts)
	}
	if opts, _ := parseOptions(nil); opts.otherMCP != nil || opts.brave {
		t.Errorf("sin flags no se debe fijar nada: %+v", opts)
	}
	var usage usageError
	if _, err := parseOptions([]string{"--other-mcp", "maybe"}); !errors.As(err, &usage) {
		t.Errorf("un valor inválido debe ser un error de uso: %v", err)
	}
	for _, removed := range []string{"--web", "--mcp-sources"} {
		if _, err := parseOptions([]string{removed, "all"}); !errors.As(err, &usage) {
			t.Errorf("%s ya no existe: %v", removed, err)
		}
	}
}

func TestDetectMCPServersReadsNamesOfLocalServers(t *testing.T) {
	env, _ := testEnvironment(t)
	project := t.TempDir()
	touch(t, filepath.Join(env.userHome, ".claude.json"), claudeFixture)
	touch(t, filepath.Join(project, ".cursor", "mcp.json"), `{"mcpServers": {"linear": {"command": "linear-mcp"}, "docs": {"command": "d"}}}`)
	touch(t, filepath.Join(env.userHome, ".claude.json"), claudeFixtureWithProject(project))
	touch(t, filepath.Join(env.userHome, ".codex", "config.toml"), "[mcp_servers.notion]\ncommand = \"notion-mcp\"\n[mcp_servers.unicorn]\ncommand = \"unicorn\"\n")

	got := detectMCPServers(env, project)
	if want := []string{"docs", "jira", "linear", "notion", "scoped"}; !slices.Equal(got, want) {
		t.Errorf("servidores detectados: %v, se esperaba %v", got, want)
	}
	if got := detectMCPServers(env, ""); slices.Contains(got, "linear") {
		t.Errorf("sin proyecto no se leen sus archivos: %v", got)
	}
}

func TestInstallWritesSourcesWithoutSecrets(t *testing.T) {
	env, _ := testEnvironment(t)
	touch(t, filepath.Join(env.userHome, ".claude.json"), claudeFixture)
	plan := Plan{Lang: spanish, Scope: scopeUser, Engine: engineNone, OtherMCP: true}
	if err := install(plan, env, &recordingUI{}); err != nil {
		t.Fatal(err)
	}

	data, err := os.ReadFile(sourcesPath(env.home))
	if err != nil {
		t.Fatal(err)
	}
	for _, leaked := range []string{secret, "JIRA_TOKEN", "jira-mcp", "command", "env"} {
		if strings.Contains(string(data), leaked) {
			t.Errorf("sources.toml no debe contener %q:\n%s", leaked, data)
		}
	}
	entries, err := readRegistry(env.home)
	if err != nil || len(entries) != 1 || entries[0].Kind != kindSources || entries[0].File != sourcesPath(env.home) || entries[0].Scope != scopeUser {
		t.Errorf("registro inesperado: %+v (%v)", entries, err)
	}
}

func TestWriteSourcesKeepsForeignKeys(t *testing.T) {
	home := t.TempDir()
	existing := `language = "es-AR"
web = ["github"]

[limits]
candidates = 4

[keys]
other = "OTHER_KEY"

[mcp.docs]
command = "docs-mcp"
args = ["--x"]

[mcp.old]
`
	if err := os.WriteFile(sourcesPath(home), []byte(existing), 0o644); err != nil {
		t.Fatal(err)
	}
	if _, err := writeSources(home, Plan{OtherMCP: true, Brave: true}); err != nil {
		t.Fatal(err)
	}

	var got struct {
		Language string
		Web      []string
		Limits   map[string]int64
		Keys     map[string]string
		MCP      map[string]map[string]any
	}
	data, err := os.ReadFile(sourcesPath(home))
	if err != nil {
		t.Fatal(err)
	}
	if err := toml.Unmarshal(data, &got); err != nil {
		t.Fatal(err)
	}
	if got.Language != "es-AR" || got.Limits["candidates"] != 4 || !slices.Equal(got.Web, []string{"github"}) {
		t.Errorf("se perdieron claves ajenas:\n%s", data)
	}
	if got.Keys["other"] != "OTHER_KEY" || got.Keys["brave"] != braveKeyID {
		t.Errorf("keys: %v", got.Keys)
	}
	if got.MCP["docs"]["command"] != "docs-mcp" {
		t.Errorf("la definición propia de docs no se conserva:\n%s", data)
	}
	if _, stale := got.MCP["old"]; stale {
		t.Errorf("la referencia vacía anterior debía quitarse:\n%s", data)
	}
}

func TestWriteSourcesCombinations(t *testing.T) {
	const keysBlock = "# Id de cada key en el almacén seguro del sistema (o variable de entorno). [keys] brave = 'UNICORN_KEY_BRAVE'"
	cases := map[string]struct {
		plan Plan
		want string // sources.toml con los espacios normalizados
	}{
		"nada":        {Plan{}, "[mcp]"},
		"otros MCP":   {Plan{OtherMCP: true}, ""},
		"solo Brave":  {Plan{Brave: true}, keysBlock + " [mcp]"},
		"todo activo": {Plan{OtherMCP: true, Brave: true}, keysBlock},
	}
	for name, test := range cases {
		t.Run(name, func(t *testing.T) {
			home := t.TempDir()
			if _, err := writeSources(home, test.plan); err != nil {
				t.Fatal(err)
			}
			text := mcpRead(t, sourcesPath(home))
			if got := strings.Join(strings.Fields(text), " "); got != test.want {
				t.Errorf("sources.toml:\n%s", text)
			}
		})
	}
}

func TestSourcesSummary(t *testing.T) {
	const free = "web (wikipedia, stackoverflow, github, hackernews, arxiv, crates, npm, pypi, ddg)"
	cases := map[string]struct {
		plan Plan
		want string
	}{
		"nada":         {Plan{Lang: spanish}, free + " · otros MCP: desactivado"},
		"con MCP":      {Plan{Lang: spanish, OtherMCP: true, FoundMCP: []string{"jira", "github"}}, free + " · otros MCP: se intentará con jira, github"},
		"MCP sin nada": {Plan{Lang: spanish, OtherMCP: true}, free + " · otros MCP: ninguno detectado"},
		"todo":         {Plan{Lang: english, Brave: true, OtherMCP: true, FoundMCP: []string{"jira"}}, free + " · Brave ✓ · other MCP: will try jira"},
	}
	for name, test := range cases {
		if got := test.plan.sourcesSummary(); got != test.want {
			t.Errorf("%s: %q", name, got)
		}
	}
}

// runInstall ejecuta el instalador completo con la skill real, en modo --yes
// y solo con la skill de Claude Code, y devuelve lo que mostró.
func runInstall(t *testing.T, env environment, project string, extra ...string) string {
	t.Helper()
	template, err := os.ReadFile(filepath.Join("..", "skills", "unicorn", "SKILL.md"))
	if err != nil {
		t.Fatal(err)
	}
	env.payload = fstest.MapFS{binaryName(): {Data: []byte("binario")}, skillTemplateName: {Data: template}}
	args := append([]string{"--yes", "--plain", "--clients", "Claude Code", "--components", "skill", "--project", project}, extra...)
	var out strings.Builder
	if err := run(args, strings.NewReader(""), &out, env); err != nil {
		t.Fatal(err)
	}
	return out.String()
}

func projectSkill(t *testing.T, project string) string {
	t.Helper()
	return mcpRead(t, filepath.Join(project, ".claude", "skills", "unicorn", "SKILL.md"))
}

func TestYesInstallsWithoutOtherMCPNorBrave(t *testing.T) {
	env, _ := testEnvironment(t)
	project := t.TempDir()
	out := runInstall(t, env, project)

	skill := projectSkill(t, project)
	assertAbsent(t, skill, "mcp sources", "brave", "{{", "<!--")
	if !strings.Contains(skill, "wikipedia") {
		t.Errorf("la skill debe listar las fuentes web:\n%s", skill)
	}
	if got := strings.Join(strings.Fields(mcpRead(t, sourcesPath(env.home))), " "); got != "[mcp]" {
		t.Errorf("sources.toml: %q", got)
	}
	if !strings.Contains(out, "otros MCP: desactivado") || strings.Contains(out, "Brave ✓") {
		t.Errorf("resumen inesperado:\n%s", out)
	}
	if keyStored(braveKeyID) {
		t.Error("sin --brave no se guarda ninguna key")
	}
}

func TestOtherMCPYesOmitsMCPKey(t *testing.T) {
	env, _ := testEnvironment(t)
	touch(t, filepath.Join(env.userHome, ".claude.json"), claudeFixture)
	project := t.TempDir()
	out := runInstall(t, env, project, "--other-mcp", "yes")

	if _, has := readSources(t, env.home)[keyMCP]; has {
		t.Error("con --other-mcp yes sources.toml no debe tener la clave mcp")
	}
	if skill := projectSkill(t, project); !strings.Contains(skill, "MCP sources (`--mcp x`): `unicorn sources` lists them.") {
		t.Errorf("falta la línea de MCP:\n%s", skill)
	}
	if !strings.Contains(out, "otros MCP: se intentará con docs, jira") {
		t.Errorf("resumen inesperado:\n%s", out)
	}
}

// TestBraveKeyOnlyGoesToTheStore comprueba que la key va al almacén y que su
// valor no aparece en ningún archivo ni en la salida.
func TestBraveKeyOnlyGoesToTheStore(t *testing.T) {
	const braveSecret = "BSA-super-secret-value-42"
	env, _ := testEnvironment(t)
	env = withVars(env, map[string]string{braveKeyID: braveSecret})
	project := t.TempDir()
	out := runInstall(t, env, project, "--brave")

	if got, err := keyring.Get(keyringService, braveKeyID); err != nil || got != braveSecret {
		t.Fatalf("la key no está en el almacén: %q, %v", got, err)
	}
	if got := readSources(t, env.home)["keys"]; !reflect.DeepEqual(got, map[string]any{"brave": braveKeyID}) {
		t.Errorf("[keys]: %v", got)
	}
	if !strings.Contains(out, "Brave ✓") || !strings.Contains(projectSkill(t, project), "ddg, brave") {
		t.Errorf("Brave debe figurar en el resumen y en la skill:\n%s", out)
	}
	if registry := mcpRead(t, registryPath(env.home)); !strings.Contains(registry, braveKeyID) {
		t.Errorf("el registro debe anotar el id de la key:\n%s", registry)
	}
	assertNoFileContains(t, braveSecret, env.home, env.userHome, project)
	if strings.Contains(out, braveSecret) {
		t.Error("la salida no debe mostrar la key")
	}

	if err := uninstall(env, &recordingUI{}, true); err != nil {
		t.Fatal(err)
	}
	if keyStored(braveKeyID) {
		t.Error("la desinstalación debía borrar la key del almacén")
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

// TestBraveWizardAsksBothQuestions: con todo lo demás por flags, el asistente
// pregunta por los otros MCP (no), por Brave (sí) y por la key.
func TestBraveWizardAsksBothQuestions(t *testing.T) {
	const braveSecret = "typed-key-777"
	env, _ := testEnvironment(t)
	project := t.TempDir()
	input := "n\ns\n" + braveSecret + "\nn\ns\n" // otros MCP, Brave, key, AGENTS.md y confirmación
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

func TestUninstallRemovesSources(t *testing.T) {
	env, _, _ := installedEnvironment(t)
	if !fileExists(sourcesPath(env.home)) {
		t.Fatal("la instalación no escribió sources.toml")
	}
	found, err := detect(env)
	if err != nil || !slices.ContainsFunc(found.items, func(item installation) bool { return item.Kind == kindSources }) {
		t.Fatalf("la detección no incluye sources.toml: %+v (%v)", found.items, err)
	}
	if err := uninstall(env, &recordingUI{}, true); err != nil {
		t.Fatal(err)
	}
	if fileExists(sourcesPath(env.home)) {
		t.Error("la desinstalación debía borrar sources.toml")
	}
}
