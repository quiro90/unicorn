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
	writeText(t, unicornConfigPath(env.home), "[output]\ntotal_tokens = 900\n")
	if _, err := install(Plan{Lang: spanish}, env, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	got := readText(t, unicornConfigPath(env.home))
	if !strings.Contains(got, "total_tokens = 900") || !strings.Contains(got, "language = 'es'") {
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

	result, err := service.Apply(ApplyRequest{Language: "es", Clients: []string{"Qoder CLI"},
		Providers: []ProviderRequest{{Name: "gemini", Key: "g-1"}}})
	if err != nil {
		t.Fatal(err)
	}
	if stops != 0 || downloads != 0 || readText(t, bin) != "binario en uso" {
		t.Fatalf("Apply reinstaló: stops=%d downloads=%d", stops, downloads)
	}
	if savedKey(t, "UNICORN_KEY_GEMINI") != "g-1" || !fileExists(filepath.Join(service.env.userHome, ".qoder", "settings.json")) {
		t.Fatal("Apply no escribió la clave o el hook")
	}
	if len(result.Next) != 1 || result.Next[0].Client != "Qoder CLI" || result.Next[0].Kind != "note" {
		t.Fatalf("falta el aviso de Qoder: %+v", result.Next)
	}
	again, err := service.Apply(ApplyRequest{Language: "es", Clients: []string{"Qoder CLI"}, Providers: []ProviderRequest{{Name: "gemini"}}})
	if err != nil || len(again.Next) != 0 {
		t.Fatalf("con el hook ya escrito no se repite el aviso: %+v %v", again.Next, err)
	}

	if _, err := service.Reapply(); err == nil || stops != 1 || downloads != 1 {
		t.Fatalf("Reapply sigue siendo la reparación completa: err=%v stops=%d downloads=%d", err, stops, downloads)
	}
}

// TestAnInterruptedInstallIsResumed: si la descarga de modelos falla, la clave y los agentes ya
// quedaron, el estado dice que la instalación está a medias y un segundo intento la termina.
func TestAnInterruptedInstallIsResumed(t *testing.T) {
	service, _, _ := testService(t)
	service.env.models = func(string, UI) error { return fmt.Errorf("sin red") }
	req := ApplyRequest{Language: "es", Clients: []string{"Cursor"}, Providers: []ProviderRequest{{Name: "gemini", Key: "g-1"}}}
	if _, err := service.Install(req); err == nil {
		t.Fatal("se esperaba el error de descarga")
	}
	state := service.State()
	if state.Installed || !state.Partial || savedKey(t, "UNICORN_KEY_GEMINI") != "g-1" {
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
// nuevo, con un CLI falso que valida unicorn.toml y apis.toml (incompatibles si dicen
// "obsolete") y responde sessions con status.
func reinstallEnvironment(t *testing.T, keep UninstallKeep, prepare func(env environment), status string) (environment, *[]string) {
	t.Helper()
	env, _, _ := installedEnvironment(t)
	prepare(env)
	if err := uninstall(env, keep, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	var calls []string
	env.schedule = scheduler{goos: "linux", home: env.home, userHome: env.userHome, system: func(name string, args ...string) error {
		calls = append(calls, name+" "+strings.Join(args, " "))
		return nil
	}}
	env.cli.run = func(_ string, args ...string) ([]byte, error) {
		switch {
		case len(args) == 4 && args[3] == "--compatible":
			return []byte(fmt.Sprint(!strings.Contains(readText(t, args[2]), "obsolete"))), nil
		case len(args) == 3 && args[1] == "--check":
			return nil, nil
		case len(args) == 2 && args[1] == "sessions-status":
			return []byte(status), nil
		}
		return nil, fmt.Errorf("sin binario: %v", args)
	}
	return env, &calls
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

// TestReinstallUsesKeptConfiguration: una configuración válida queda como estaba (también el
// modelo elegido para una API con su clave conservada); una incompatible se pisa.
func TestReinstallUsesKeptConfiguration(t *testing.T) {
	env, _ := reinstallEnvironment(t, UninstallKeep{Config: true, Keys: true}, func(env environment) {
		writeText(t, unicornConfigPath(env.home), "[output]\nbudget = 1234\n")
		writeText(t, apisPath(env.home), "[gemini]\nmodel = \"custom\"\n")
		if err := storeKey("UNICORN_KEY_GEMINI", "g-1"); err != nil {
			t.Fatal(err)
		}
	}, `{"enabled": false}`)
	if currentState(env).Partial {
		t.Fatal("lo conservado no debe verse como una instalación a medias")
	}
	reinstall(t, env, ApplyRequest{Language: "es", Providers: []ProviderRequest{{Name: "gemini"}}})
	if got := readText(t, unicornConfigPath(env.home)); !strings.Contains(got, "budget = 1234") || !strings.Contains(got, "language") {
		t.Errorf("unicorn.toml perdió lo conservado:\n%s", got)
	}
	if got := readText(t, apisPath(env.home)); !strings.Contains(got, "custom") {
		t.Errorf("apis.toml perdió el modelo elegido:\n%s", got)
	}

	env, _ = reinstallEnvironment(t, UninstallKeep{Config: true}, func(env environment) {
		writeText(t, unicornConfigPath(env.home), "[output]\nobsolete = 1\n")
	}, `{"enabled": false}`)
	reinstall(t, env, ApplyRequest{Language: "es"})
	if got := readText(t, unicornConfigPath(env.home)); strings.Contains(got, "obsolete") {
		t.Errorf("unicorn.toml incompatible debía pisarse:\n%s", got)
	}
}

// TestReinstallKeepsKeysAndCloudSessions: conservando todo (lo que viene marcado), reinstalar con lo
// que propone la ventana deja las claves, el modelo de cada API y Sesiones Cloud como estaban.
func TestReinstallKeepsKeysAndCloudSessions(t *testing.T) {
	all := UninstallKeep{Stats: true, Keys: true, SessionKeys: true, Memory: true, Models: true, Config: true}
	keys := map[string]string{"UNICORN_KEY_GEMINI": "api-1", "UNICORN_KEY_SESSIONS_GROQ": "cloud-1", "UNICORN_KEY_SESSIONS_CLOUDFLARE": "cloud-2"}
	env, _ := reinstallEnvironment(t, all, func(env environment) {
		writeText(t, unicornConfigPath(env.home), "[sessions]\nenabled = true\n\n[sessions_cloud]\nenabled = true\nproviders = [\"groq\", \"cloudflare\"]\ncloudflare_account = \"cuenta\"\n")
		writeText(t, apisPath(env.home), "[gemini]\nmodel = \"custom\"\n")
		for id, value := range keys {
			if err := storeKey(id, value); err != nil {
				t.Fatal(err)
			}
		}
	}, `{"enabled": true, "missing": null}`)

	reinstall(t, env, appliedRequest(currentState(env)))

	for id, value := range keys {
		if got := savedKey(t, id); got != value {
			t.Errorf("%s no conservó su valor", id)
		}
	}
	if got := readText(t, apisPath(env.home)); !strings.Contains(got, "custom") {
		t.Errorf("apis.toml perdió el modelo elegido:\n%s", got)
	}
	cloud, err := cloudConfig(env.home)
	if err != nil {
		t.Fatal(err)
	}
	if !cloudEnabled(env.home) || cloud["cloudflare_account"] != "cuenta" || !slices.Equal(cloudOrder(cloud), []string{"groq", "cloudflare"}) {
		t.Errorf("Sesiones Cloud no quedó como estaba: %v", cloud)
	}
	if !env.schedule.installed() {
		t.Error("la memoria de sesiones debía volver a programarse")
	}
}

// TestReinstallRestoresSessionMemory: activada y con todo presente vuelve a programarse; si
// falta algo, queda apagada y sin tarea.
func TestReinstallRestoresSessionMemory(t *testing.T) {
	keep := UninstallKeep{Config: true, Models: true}
	env, calls := reinstallEnvironment(t, keep, func(env environment) {
		writeText(t, sessionsSetupPath(env.home), `{"interval": 30}`)
	}, `{"enabled": true, "missing": null}`)
	reinstall(t, env, ApplyRequest{Language: "es"})
	timer := filepath.Join(env.schedule.systemdDir(), systemdUnit+".timer")
	if !fileExists(timer) || !strings.Contains(readText(t, timer), "30min") {
		t.Fatalf("debía programarse cada 30 minutos (%v)", *calls)
	}

	env, _ = reinstallEnvironment(t, keep, func(env environment) {
		writeText(t, unicornConfigPath(env.home), "[sessions]\nenabled = true\n")
	}, `{"enabled": true, "missing": "model"}`)
	reinstall(t, env, ApplyRequest{Language: "es"})
	if got := readText(t, unicornConfigPath(env.home)); !strings.Contains(got, "enabled = false") {
		t.Errorf("debía apagarse:\n%s", got)
	}
	if env.schedule.installed() {
		t.Error("no debía quedar tarea")
	}
}
