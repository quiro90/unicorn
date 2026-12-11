package main

import (
	"path/filepath"
	"strings"
	"testing"

	"go.yaml.in/yaml/v3"
)

// hermesConfig es un config.yaml de la persona: comentarios, otras claves y un hook propio en el
// mismo evento que usa unicorn.
const hermesConfig = `# my Hermes setup
model:
  provider: openrouter # keep this comment
hooks:
  pre_tool_call:
    - matcher: "write_file"
      command: "~/.hermes/agent-hooks/guard.sh"
`

// TestHermesHooksFollowTheSelection: elegir un perfil de Hermes agrega las entradas de unicorn a
// su config.yaml sin tocar lo demás; reaplicar no las duplica; desmarcarlo deja el archivo como
// estaba; un config.yaml roto no se pisa.
func TestHermesHooksFollowTheSelection(t *testing.T) {
	service, _, _ := testService(t)
	main := filepath.Join(service.env.userHome, ".hermes")
	coder := filepath.Join(main, "profiles", "coder")
	config := func(profile string) string { return filepath.Join(profile, "config.yaml") }
	writeText(t, config(main), hermesConfig)
	writeText(t, config(coder), "model:\n  provider: local\n")
	apply := func(profiles ...string) Result {
		t.Helper()
		req := ApplyRequest{Language: "es", Clients: []string{"Cursor"}}
		if len(profiles) > 0 {
			req.Clients = append(req.Clients, "Hermes Agent")
			req.Profiles = map[string][]string{"Hermes Agent": profiles}
		}
		result, err := service.Install(req)
		if err != nil {
			t.Fatal(err)
		}
		return result
	}

	first := apply(main, coder)
	got := readText(t, config(main))
	for _, want := range []string{"# my Hermes setup", "# keep this comment", "guard.sh",
		"hook pre-tool --agent hermes", "hook session-start --agent hermes", "terminal|search_files|web_search|web_extract", "pre_llm_call"} {
		if !strings.Contains(got, want) {
			t.Errorf("falta %q en:\n%s", want, got)
		}
	}
	if strings.Contains(got, "post-tool") || strings.Contains(got, "fail_closed") || strings.Contains(got, "hooks_auto_accept") {
		t.Fatalf("escribió algo que no corresponde:\n%s", got)
	}
	if !hasNote(first, "Hermes Agent") || !fileExists(filepath.Join(coder, "skills", "unicorn", "SKILL.md")) {
		t.Fatalf("aviso o skill del perfil: %+v", first.Next)
	}
	apply(main, coder)
	if again := readText(t, config(main)); strings.Count(again, "--agent hermes") != 2 {
		t.Fatalf("reaplicar duplicó las entradas:\n%s", again)
	}
	preview, err := service.UninstallPreview()
	if err != nil {
		t.Fatal(err)
	}
	listed := map[string]bool{}
	for _, item := range preview.Items {
		if item.Client == "Hermes Agent" {
			listed[item.Kind+" "+item.File] = true
		}
	}
	if !listed[kindHook+" "+config(coder)] || !listed[kindSkill+" "+filepath.Join(coder, "skills", "unicorn", "SKILL.md")] {
		t.Fatalf("la vista previa no lista el hook y la skill del perfil: %v", listed)
	}

	apply(main)
	if got := readText(t, config(coder)); strings.Contains(got, "hermes") || !strings.Contains(got, "provider: local") {
		t.Fatalf("desmarcar el perfil no lo dejó como estaba:\n%s", got)
	}
	apply()
	got = readText(t, config(main))
	if strings.Contains(got, "--agent hermes") || !strings.Contains(got, "guard.sh") || !strings.Contains(got, "# keep this comment") {
		t.Fatalf("quitar debe dejar lo de la persona:\n%s", got)
	}

	writeText(t, config(coder), "hooks: [not, a, map]\n")
	result := apply(coder)
	if readText(t, config(coder)) != "hooks: [not, a, map]\n" {
		t.Fatal("se pisó un config.yaml con forma inesperada")
	}
	manual := false
	for _, step := range result.Next {
		manual = manual || (step.Client == "Hermes Agent" && step.Kind == "manual")
	}
	if !manual {
		t.Fatalf("falta el paso manual: %+v", result.Next)
	}
}

// TestHermesRemoteTerminalSkipsPreTool: con `terminal.backend` remoto solo se registra la guía.
func TestHermesRemoteTerminalSkipsPreTool(t *testing.T) {
	spec := *clientNamed("Hermes Agent").hook
	data, err := mergeHooks([]byte("terminal:\n  backend: docker\n"), testBin, spec)
	if err != nil {
		t.Fatal(err)
	}
	if strings.Contains(string(data), "pre-tool") || !strings.Contains(string(data), "session-start") {
		t.Fatalf("con terminal remota:\n%s", data)
	}
	for backend, remote := range map[string]bool{"": false, "terminal:\n  backend: local\n": false, "terminal:\n  backend: ssh\n": true} {
		if hermesRemoteTerminal([]byte(backend)) != remote {
			t.Errorf("%q: remota = %v", backend, !remote)
		}
	}
}

// TestHermesCommandQuotesAPathWithSpaces: Hermes parte el comando con shlex (POSIX) o con
// posix=False en Windows; la ruta va con barras normales y entre comillas dobles, que valen en
// los dos.
func TestHermesCommandQuotesAPathWithSpaces(t *testing.T) {
	spec := *clientNamed("Hermes Agent").hook
	bin := filepath.Join(t.TempDir(), "Program Files", "unicorn", "unicorn.exe")
	data, err := mergeHooks(nil, bin, spec)
	if err != nil {
		t.Fatal(err)
	}
	var doc struct {
		Hooks map[string][]struct{ Command string } `yaml:"hooks"`
	}
	if err := yaml.Unmarshal(data, &doc); err != nil {
		t.Fatal(err)
	}
	command := doc.Hooks["pre_tool_call"][0].Command
	if !strings.HasPrefix(command, `"`+filepath.ToSlash(bin)+`" hook pre-tool`) || strings.Contains(command, `\`) {
		t.Fatalf("comando: %s", command)
	}
}

// TestHermesNestedProfileLeavesTheMainOneUnchecked: los perfiles de Hermes están dentro de la
// carpeta principal; instalar solo en uno no marca la principal en la ventana, así que reaplicar
// no la suma.
func TestHermesNestedProfileLeavesTheMainOneUnchecked(t *testing.T) {
	service, _, _ := testService(t)
	main := filepath.Join(service.env.userHome, ".hermes")
	coder := filepath.Join(main, "profiles", "coder")
	writeText(t, filepath.Join(main, "config.yaml"), "model:\n  provider: local\n")
	writeText(t, filepath.Join(coder, "config.yaml"), "model:\n  provider: local\n")
	if _, err := service.Install(ApplyRequest{Language: "es", Clients: []string{"Hermes Agent"},
		Profiles: map[string][]string{"Hermes Agent": {coder}}}); err != nil {
		t.Fatal(err)
	}
	selected := map[string]bool{}
	for _, client := range service.State().Clients {
		if client.Name == "Hermes Agent" {
			for _, profile := range client.Profiles {
				selected[profile.Path] = profile.Selected
			}
		}
	}
	if selected[main] || !selected[coder] {
		t.Fatalf("perfiles marcados: %v", selected)
	}
	if _, err := service.Reapply(); err != nil {
		t.Fatal(err)
	}
	if strings.Contains(readText(t, filepath.Join(main, "config.yaml")), "--agent hermes") {
		t.Fatal("reaplicar instaló en la carpeta principal, que no estaba elegida")
	}
}
