package main

import (
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"
	"testing/fstest"

	"github.com/pelletier/go-toml/v2"
)

func TestInstallLeavesBinaryConfigAndPath(t *testing.T) {
	env, paths := testEnvironment(t)
	if _, err := install(Plan{Lang: english}, env, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	binary, err := os.ReadFile(filepath.Join(env.home, "bin", binaryName()))
	if err != nil || string(binary) != "binario falso" {
		t.Fatalf("binario inesperado: %q (%v)", binary, err)
	}
	var cfg map[string]any
	if err := toml.Unmarshal([]byte(readText(t, unicornConfigPath(env.home))), &cfg); err != nil {
		t.Fatal(err)
	}
	if ui, _ := cfg["ui"].(map[string]any); ui["language"] != "en" || len(cfg) != 1 {
		t.Errorf("unicorn.toml debe tener solo [ui] language: %v", cfg)
	}
	for _, folder := range []string{"models", "tmp"} {
		if info, err := os.Stat(filepath.Join(env.home, folder)); err != nil || !info.IsDir() {
			t.Errorf("falta la carpeta %s", folder)
		}
	}
	if len(paths.dirs) != 1 || paths.dirs[0] != filepath.Join(env.home, "bin") {
		t.Fatalf("PATH inesperado: %v", paths.dirs)
	}
}

func TestInstallKeepsTheRestOfUnicornToml(t *testing.T) {
	env, _ := testEnvironment(t)
	writeText(t, unicornConfigPath(env.home), "[output]\nmax_tokens = 4000\n")
	if _, err := install(Plan{Lang: spanish}, env, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	got := readText(t, unicornConfigPath(env.home))
	if !strings.Contains(got, "max_tokens = 4000") || !strings.Contains(got, "language = 'es'") {
		t.Errorf("unicorn.toml:\n%s", got)
	}
}

func TestInstallCopiesTheManager(t *testing.T) {
	env, _ := testEnvironment(t)
	env.self = filepath.Join(t.TempDir(), "setup.exe")
	writeText(t, env.self, "manager")
	if _, err := install(Plan{Lang: spanish}, env, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	if got := readText(t, filepath.Join(binDir(env.home), managerName())); got != "manager" {
		t.Errorf("copia del manager: %q", got)
	}
	// ejecutando la copia, no se copia sobre sí misma
	env.self = filepath.Join(binDir(env.home), managerName())
	if _, err := install(Plan{Lang: spanish}, env, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
}

func TestInstallTwiceKeepsPathSingle(t *testing.T) {
	env, paths := testEnvironment(t)
	for _, modify := range []bool{false, true} {
		if _, err := install(Plan{Lang: spanish, Modify: modify}, env, &recordingUI{}); err != nil {
			t.Fatal(err)
		}
	}
	if len(paths.dirs) != 1 {
		t.Fatalf("el PATH se duplicó: %v", paths.dirs)
	}
}

func TestInstallBinaryWithoutPayloadExplainsHowToBuild(t *testing.T) {
	_, err := installBinary(t.TempDir(), fstest.MapFS{"README.md": {Data: []byte("x")}}, spanish)
	if err == nil || !strings.Contains(err.Error(), "unicorn_build") {
		t.Fatalf("el error debería apuntar a unicorn_build: %v", err)
	}
}

func TestInstallAndUninstallStopTheEngineFirst(t *testing.T) {
	env, _ := testEnvironment(t)
	var calls []string
	env.stopEngine = func(home string) {
		_, err := os.Stat(filepath.Join(home, "bin", binaryName()))
		calls = append(calls, fmt.Sprintf("%s binario=%v", home, err == nil))
	}
	if _, err := install(Plan{Lang: english}, env, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	// antes de escribir el binario: todavía no existe
	if want := env.home + " binario=false"; len(calls) != 1 || calls[0] != want {
		t.Fatalf("install: %v, se esperaba %q", calls, want)
	}
	if err := uninstall(env, UninstallKeep{}, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	// antes de borrar <home>: el binario sigue ahí
	if want := env.home + " binario=true"; len(calls) != 2 || calls[1] != want {
		t.Fatalf("uninstall: %v, se esperaba %q", calls, want)
	}
}

// TestApplyOnlyWritesTheSelection: Aplicar cambios en el administrador no detiene el daemon, no
// copia binarios ni revisa modelos; por eso un modelo sin red no frena guardar una clave.
func TestApplyOnlyWritesTheSelection(t *testing.T) {
	service, _, _ := testService(t)
	if _, err := service.Apply(ApplyRequest{Language: "es"}); err == nil {
		t.Fatal("sin instalación completa, Apply no corre")
	}
	if _, err := service.Install(ApplyRequest{Language: "es"}); err != nil {
		t.Fatal(err)
	}
	bin := unicornBin(service.env.home)
	writeText(t, bin, "binario en uso")
	stops, downloads := 0, 0
	service.env.stopEngine = func(string) { stops++ }
	service.env.models = func(string, UI) error { downloads++; return fmt.Errorf("sin red") }

	result, err := service.Apply(ApplyRequest{Language: "es", Clients: []string{"Qoder CLI"}})
	if err != nil {
		t.Fatal(err)
	}
	if stops != 0 || downloads != 0 || readText(t, bin) != "binario en uso" {
		t.Fatalf("Apply reinstaló: stops=%d downloads=%d", stops, downloads)
	}
	if !fileExists(filepath.Join(service.env.userHome, ".qoder", "settings.json")) {
		t.Fatal("Apply no escribió el hook")
	}
	if len(result.Next) != 1 || result.Next[0].Client != "Qoder CLI" || result.Next[0].Kind != "note" {
		t.Fatalf("falta el aviso de Qoder: %+v", result.Next)
	}
	again, err := service.Apply(ApplyRequest{Language: "es", Clients: []string{"Qoder CLI"}})
	if err != nil || len(again.Next) != 0 {
		t.Fatalf("con el hook ya escrito no se repite el aviso: %+v %v", again.Next, err)
	}

	if _, err := service.Reapply(); err == nil || stops != 1 || downloads != 1 {
		t.Fatalf("Reapply sigue siendo la reparación completa: err=%v stops=%d downloads=%d", err, stops, downloads)
	}
}

// TestAnInterruptedInstallIsResumed: si la descarga de modelos falla, los agentes ya quedaron, el estado dice que la instalación está a medias y un segundo intento la termina.
func TestAnInterruptedInstallIsResumed(t *testing.T) {
	service, _, _ := testService(t)
	service.env.models = func(string, UI) error { return fmt.Errorf("sin red") }
	req := ApplyRequest{Language: "es", Clients: []string{"Cursor"}}
	if _, err := service.Install(req); err == nil {
		t.Fatal("se esperaba el error de descarga")
	}
	state := service.State()
	if state.Installed || !state.Partial {
		t.Fatalf("instalación a medias mal informada: installed=%v partial=%v", state.Installed, state.Partial)
	}
	if !slices.ContainsFunc(state.Clients, func(c ClientState) bool { return c.Name == "Cursor" && c.Selected }) {
		t.Fatal("el reintento debe proponer los agentes ya escritos")
	}

	service.env.models = func(string, UI) error { return nil }
	if _, err := service.Install(appliedRequest(state)); err != nil {
		t.Fatal(err)
	}
	if state := service.State(); !state.Installed || state.Partial {
		t.Fatal("el reintento debía completar la instalación")
	}
}

// reinstallEnvironment desinstala conservando keep y devuelve el entorno listo para instalar de
// nuevo, con un CLI falso que valida unicorn.toml (incompatible si dice "obsolete").
func reinstallEnvironment(t *testing.T, keep UninstallKeep, prepare func(env environment)) environment {
	t.Helper()
	env, _, _ := installedEnvironment(t)
	prepare(env)
	if err := uninstall(env, keep, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	env.cli.run = func(_ string, args ...string) ([]byte, error) {
		switch {
		case len(args) == 4 && args[3] == "--compatible":
			return []byte(fmt.Sprint(!strings.Contains(readText(t, args[2]), "obsolete"))), nil
		case len(args) == 3 && args[1] == "--check":
			return nil, nil
		}
		return nil, fmt.Errorf("sin binario: %v", args)
	}
	return env
}

func reinstall(t *testing.T, env environment, req ApplyRequest) {
	t.Helper()
	plan, err := newPlan(req, env, spanish)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := install(plan, env, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
}

// TestReinstallUsesKeptConfiguration: una configuración válida queda como estaba; una
// incompatible se pisa.
func TestReinstallUsesKeptConfiguration(t *testing.T) {
	env := reinstallEnvironment(t, UninstallKeep{Config: true}, func(env environment) {
		writeText(t, unicornConfigPath(env.home), "[output]\nbudget = 1234\n")
	})
	if currentState(env).Partial {
		t.Fatal("lo conservado no debe verse como una instalación a medias")
	}
	reinstall(t, env, ApplyRequest{Language: "es"})
	if got := readText(t, unicornConfigPath(env.home)); !strings.Contains(got, "budget = 1234") || !strings.Contains(got, "language") {
		t.Errorf("unicorn.toml perdió lo conservado:\n%s", got)
	}

	env = reinstallEnvironment(t, UninstallKeep{Config: true}, func(env environment) {
		writeText(t, unicornConfigPath(env.home), "[output]\nobsolete = 1\n")
	})
	reinstall(t, env, ApplyRequest{Language: "es"})
	if got := readText(t, unicornConfigPath(env.home)); strings.Contains(got, "obsolete") {
		t.Errorf("unicorn.toml incompatible debía pisarse:\n%s", got)
	}
}

// TestReinstallLeavesLegacyFiles: los restos de versiones anteriores se ignoran: instalar no los
// borra ni los usa.
func TestReinstallLeavesLegacyFiles(t *testing.T) {
	env := reinstallEnvironment(t, UninstallKeep{}, func(env environment) {})
	legacy := filepath.Join(env.home, "memory", "sessions.db")
	writeText(t, legacy, "viejo")
	reinstall(t, env, ApplyRequest{Language: "es"})
	if readText(t, legacy) != "viejo" {
		t.Error("instalar no debía tocar los restos")
	}
}
