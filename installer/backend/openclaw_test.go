package main

import (
	"errors"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"
)

// TestOpenClawPluginFollowsTheSelection: elegir un perfil de OpenClaw escribe el plugin (script
// con el binario y su manifiesto) y lo activa con la CLI del perfil; reaplicar no lo cambia;
// desmarcar el perfil lo desactiva y borra la carpeta; una carpeta unicorn/ de la persona no se
// toca.
func TestOpenClawPluginFollowsTheSelection(t *testing.T) {
	service, _, _ := testService(t)
	home := service.env.userHome
	main, work := filepath.Join(home, ".openclaw"), filepath.Join(home, ".openclaw-work")
	for _, profile := range []string{main, work} {
		touch(t, filepath.Join(profile, "openclaw.json"), "{}")
	}
	var calls []string
	service.env.agentCLI = func(name string, args ...string) error {
		calls = append(calls, name+" "+strings.Join(args, " "))
		return nil
	}
	apply := func(profiles ...string) Result {
		t.Helper()
		req := ApplyRequest{Language: "es", Clients: []string{"Cursor"}}
		if len(profiles) > 0 {
			req.Clients = append(req.Clients, "OpenClaw")
			req.Profiles = map[string][]string{"OpenClaw": profiles}
		}
		result, err := service.Install(req)
		if err != nil {
			t.Fatal(err)
		}
		return result
	}
	plugin := func(profile string) string { return filepath.Join(profile, "extensions", "unicorn", "index.ts") }
	manifest := func(profile string) string {
		return filepath.Join(profile, "extensions", "unicorn", "openclaw.plugin.json")
	}

	first := apply(main, work)
	for _, profile := range []string{main, work} {
		if !openclawScript.owns([]byte(readText(t, plugin(profile)))) || !strings.Contains(readText(t, manifest(profile)), `"onCapabilities": ["hook"]`) {
			t.Fatalf("plugin o manifiesto en %s", profile)
		}
	}
	if !strings.Contains(readText(t, plugin(main)), `"--agent", "openclaw"`) || strings.Contains(readText(t, plugin(main)), "__UNICORN_BIN__") {
		t.Fatal("el plugin no llama al hook de openclaw")
	}
	wantEnable := []string{"openclaw plugins enable unicorn", "openclaw --profile work plugins enable unicorn"}
	if !slices.Equal(calls, wantEnable) || !hasNote(first, "OpenClaw") {
		t.Fatalf("activación %v o aviso %+v", calls, first.Next)
	}
	calls = nil
	if again := apply(main, work); hasNote(again, "OpenClaw") {
		t.Fatalf("sin cambios no se repite el aviso: %+v", again.Next)
	}

	calls = nil
	apply(main)
	if fileExists(filepath.Dir(plugin(work))) || !fileExists(plugin(main)) {
		t.Fatal("desmarcar el perfil no borró su plugin o borró el del otro")
	}
	if !slices.Contains(calls, "openclaw --profile work plugins disable unicorn") {
		t.Fatalf("no se desactivó: %v", calls)
	}

	writeText(t, plugin(work), "// mine\nexport default function () {}\n")
	apply(main, work)
	if readText(t, plugin(work)) != "// mine\nexport default function () {}\n" {
		t.Fatal("se tocó el index.ts de la persona")
	}
	apply(main)
	if !fileExists(plugin(work)) {
		t.Fatal("desmarcar el perfil borró la carpeta de la persona")
	}
}

// TestOpenClawWithoutItsCLIGetsTheCommand: sin `openclaw` en el PATH el plugin se escribe igual y
// el paso para hacer a mano trae el comando exacto; desinstalar no falla por eso.
func TestOpenClawWithoutItsCLIGetsTheCommand(t *testing.T) {
	service, _, _ := testService(t)
	profile := filepath.Join(service.env.userHome, ".openclaw-ops")
	touch(t, filepath.Join(profile, "openclaw.json"), "{}")
	result, err := service.Install(ApplyRequest{Language: "en", Clients: []string{"OpenClaw"},
		Profiles: map[string][]string{"OpenClaw": {profile}}})
	if err != nil {
		t.Fatal(err)
	}
	manual := false
	for _, step := range result.Next {
		manual = manual || (step.Client == "OpenClaw" && step.Kind == "manual" && strings.Contains(step.Text, "openclaw --profile ops plugins enable unicorn"))
	}
	if !manual {
		t.Fatalf("falta el comando para activar a mano: %+v", result.Next)
	}
	if err := service.Uninstall(UninstallKeep{}); err != nil {
		t.Fatal(err)
	}
	if fileExists(filepath.Join(profile, "extensions", "unicorn")) {
		t.Fatal("desinstalar no borró el plugin")
	}

	service.env.agentCLI = func(string, ...string) error { return errors.New("gateway busy") }
	if _, err := disableOpenClawPlugin(service.env, filepath.Join(profile, "extensions", "unicorn", "index.ts")); err == nil {
		t.Fatal("un fallo real de la CLI debe informarse")
	}
}

// TestOpenClawWarnsWhenItsCLIIsGoneOnRemoval: si el plugin se activó y después `openclaw` ya no
// está, desmarcar el perfil o desinstalar no fallan, pero avisan el comando para desactivarlo.
func TestOpenClawWarnsWhenItsCLIIsGoneOnRemoval(t *testing.T) {
	service, recorded, _ := testService(t)
	main, work := filepath.Join(service.env.userHome, ".openclaw"), filepath.Join(service.env.userHome, ".openclaw-work")
	for _, profile := range []string{main, work} {
		touch(t, filepath.Join(profile, "openclaw.json"), "{}")
	}
	service.env.agentCLI = func(string, ...string) error { return nil }
	install := func(profiles ...string) {
		t.Helper()
		if _, err := service.Install(ApplyRequest{Language: "en", Clients: []string{"OpenClaw"},
			Profiles: map[string][]string{"OpenClaw": profiles}}); err != nil {
			t.Fatal(err)
		}
	}
	install(main, work)
	service.env.agentCLI = func(string, ...string) error { return errAgentCLIMissing }

	install(main)
	if fileExists(filepath.Join(work, "extensions", "unicorn")) || !strings.Contains(recorded.joined(), "openclaw --profile work plugins disable unicorn") {
		t.Fatalf("desmarcar sin la CLI debía borrar el plugin y avisar el comando:\n%s", recorded.joined())
	}
	if err := service.Uninstall(UninstallKeep{}); err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(recorded.joined(), "openclaw plugins disable unicorn") {
		t.Fatalf("desinstalar sin la CLI debía avisar el comando:\n%s", recorded.joined())
	}
}

// TestOpenClawRemovalKeepsWhatItDidNotWrite: quitar el plugin borra el script y el manifiesto;
// un archivo de la persona en la misma carpeta queda, y con él la carpeta.
func TestOpenClawRemovalKeepsWhatItDidNotWrite(t *testing.T) {
	service, _, _ := testService(t)
	profile := filepath.Join(service.env.userHome, ".openclaw-work")
	touch(t, filepath.Join(profile, "openclaw.json"), "{}")
	if _, err := service.Install(ApplyRequest{Language: "es", Clients: []string{"OpenClaw"},
		Profiles: map[string][]string{"OpenClaw": {profile}}}); err != nil {
		t.Fatal(err)
	}
	dir := filepath.Join(profile, "extensions", "unicorn")
	writeText(t, filepath.Join(dir, "notes.md"), "mine\n")
	if err := service.Uninstall(UninstallKeep{}); err != nil {
		t.Fatal(err)
	}
	if fileExists(filepath.Join(dir, "index.ts")) || fileExists(filepath.Join(dir, "openclaw.plugin.json")) {
		t.Fatal("quedó el plugin")
	}
	if readText(t, filepath.Join(dir, "notes.md")) != "mine\n" {
		t.Fatal("se borró un archivo de la persona")
	}
}

// TestOpenClawReapplyRepairsAPartialPlugin: si el manifiesto no se pudo escribir, el paso manual
// lo dice y no se activa un plugin incompleto; al reaplicar se completa y se activa.
func TestOpenClawReapplyRepairsAPartialPlugin(t *testing.T) {
	service, _, _ := testService(t)
	profile := filepath.Join(service.env.userHome, ".openclaw-work")
	touch(t, filepath.Join(profile, "openclaw.json"), "{}")
	manifest := filepath.Join(profile, "extensions", "unicorn", "openclaw.plugin.json")
	if err := os.MkdirAll(manifest, 0o755); err != nil { // una carpeta en su lugar: no se puede escribir
		t.Fatal(err)
	}
	var calls int
	service.env.agentCLI = func(string, ...string) error { calls++; return nil }
	apply := func() Result {
		t.Helper()
		result, err := service.Install(ApplyRequest{Language: "en", Clients: []string{"OpenClaw"},
			Profiles: map[string][]string{"OpenClaw": {profile}}})
		if err != nil {
			t.Fatal(err)
		}
		return result
	}
	first := apply()
	incomplete := slices.ContainsFunc(first.Next, func(step NextStep) bool {
		return step.Kind == "manual" && strings.Contains(step.Text, "could not complete")
	})
	if !incomplete || calls != 0 {
		t.Fatalf("paso manual %v o activación de un plugin incompleto (%d): %+v", incomplete, calls, first.Next)
	}
	if err := os.Remove(manifest); err != nil {
		t.Fatal(err)
	}
	apply()
	if !strings.Contains(readText(t, manifest), `"id"`) || calls != 1 {
		t.Fatalf("reaplicar no completó el manifiesto o no activó (%d)", calls)
	}
}

// TestOpenClawProfilesAreTheOnesItsCLICanName: solo ~/.openclaw-<nombre> es un perfil; otra
// carpeta ~/.openclaw* no se puede nombrar con --profile.
func TestOpenClawProfilesAreTheOnesItsCLICanName(t *testing.T) {
	env, _ := testEnvironment(t)
	for _, name := range []string{".openclaw", ".openclaw-work", ".openclaw-", ".openclawbackup"} {
		touch(t, filepath.Join(env.userHome, name, "openclaw.json"), "{}")
	}
	want := []string{filepath.Join(env.userHome, ".openclaw"), filepath.Join(env.userHome, ".openclaw-work")}
	if got := env.openclawProfiles(); !slices.Equal(got, want) {
		t.Fatalf("perfiles %v, se esperaba %v", got, want)
	}
}
