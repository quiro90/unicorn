package main

import (
	"archive/tar"
	"archive/zip"
	"bytes"
	"compress/gzip"
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"
)

func TestLlamaCatalogLoadsWithABuildPerSystemAndTheModel(t *testing.T) {
	c, err := loadLlamaCatalog()
	if err != nil {
		t.Fatal(err)
	}
	if c.Build == 0 || c.Tag == "" || len(c.Models) != 2 || c.Models[0].Title != "Gemma 4 E4B" {
		t.Fatalf("catálogo incompleto: %+v", c)
	}
	for _, m := range c.Models {
		if len(m.Files) != 1 || len(m.Revision) != 40 || len(m.Files[0].SHA256) != 64 || m.Title == "" || m.MemoryGB == 0 {
			t.Errorf("modelo incompleto: %+v", m)
		}
	}
	for _, sys := range []struct{ goos, goarch string }{{"windows", "amd64"}, {"linux", "amd64"}, {"darwin", "arm64"}} {
		for _, vulkan := range []bool{true, false} {
			if _, ok := c.pick(fakeSystem(c, sys.goos, sys.goarch, vulkan)); !ok {
				t.Errorf("sin build para %s/%s vulkan=%v", sys.goos, sys.goarch, vulkan)
			}
		}
	}
}

func TestPickPrefersVulkanThenCPUAndMetalOnAppleSilicon(t *testing.T) {
	c, _ := loadLlamaCatalog()
	cases := []struct {
		goos, goarch string
		vulkan       bool
		accel        string
	}{
		{"windows", "amd64", true, "vulkan"},
		{"windows", "amd64", false, "cpu"},
		{"linux", "arm64", true, "vulkan"},
		{"darwin", "arm64", true, "metal"},
		{"darwin", "amd64", true, "cpu"},
	}
	for _, tc := range cases {
		b, _ := c.pick(fakeSystem(c, tc.goos, tc.goarch, tc.vulkan))
		if b.Accel != tc.accel || b.OS != tc.goos {
			t.Errorf("%s/%s vulkan=%v: %+v", tc.goos, tc.goarch, tc.vulkan, b)
		}
	}
	if _, ok := c.pick(fakeSystem(c, "plan9", "amd64", false)); ok {
		t.Error("no debería haber build para plan9")
	}
}

func TestParseBuildReadsOldAndNewVersionLines(t *testing.T) {
	cases := map[string]int{
		"version: 1.1.1-dev (build 12999, commit 66f43d51f)": 12999,
		"version: 4100 (abc123)\nbuilt with gcc":             4100,
		"llama-server: command not found":                    0,
	}
	for text, want := range cases {
		if got := parseBuild(text); got != want {
			t.Errorf("%q: %d, esperado %d", text, got, want)
		}
	}
}

func TestFindServersMarksOldAndOwnWithoutRepeating(t *testing.T) {
	env, _ := testEnvironment(t)
	c, _ := loadLlamaCatalog()
	own := filepath.Join(llamaDir(env.home), "vulkan", "llama-server")
	other := filepath.Join(env.userHome, "tools", "llama-server")
	writeText(t, own, "x")
	writeText(t, other, "x")
	sys := fakeSystem(c, "linux", "amd64", true)
	sys.lookPath = func(string) (string, error) { return other, nil }
	sys.build = func(bin string) int {
		if bin == other {
			return 100
		}
		return c.Build
	}
	found := findServers(env.home, sys, env.getenv, c.Build)
	if len(found) != 2 {
		t.Fatalf("encontrados: %+v", found)
	}
	if !found[0].Own || found[0].Old || found[1].Own || !found[1].Old {
		t.Fatalf("propio/viejo mal marcados: %+v", found)
	}
}

func TestInstallBuildVerifiesAndExtractsBothFormats(t *testing.T) {
	files := map[string]string{"llama-server": "#!/bin/sh", "lib/libllama.so": "lib"}
	for _, name := range []string{"llama-b1-bin-ubuntu-x64.tar.gz", "llama-b1-bin-win-cpu-x64.zip"} {
		t.Run(name, func(t *testing.T) {
			env, _ := testEnvironment(t)
			var archive []byte
			goos := "linux"
			if strings.HasSuffix(name, ".zip") {
				goos = "windows"
				archive = zipOf(t, map[string]string{"llama-server.exe": "exe", "ggml.dll": "dll"})
			} else {
				archive = tarGzOf(t, "llama-b1/", files)
			}
			server := serveFile(t, "/ggml-org/llama.cpp/releases/download/b1/"+name, archive)
			b := llamaBuild{OS: goos, Arch: "amd64", Accel: "cpu", Name: name, Size: int64(len(archive)), SHA256: sha(archive)}
			sys := llamaSystem{githubHost: server.URL, client: server.Client()}
			path, err := installBuild(env.home, b, "b1", sys, &recordingUI{})
			if err != nil {
				t.Fatal(err)
			}
			if path != filepath.Join(llamaDir(env.home), "cpu", serverName(goos)) || !fileExists(path) {
				t.Fatalf("servidor en %s", path)
			}
			if fileExists(filepath.Join(llamaDir(env.home), name)) {
				t.Error("el paquete descargado debería borrarse")
			}
			if goos == "linux" && !fileExists(filepath.Join(llamaDir(env.home), "cpu", "lib", "libllama.so")) {
				t.Error("falta la carpeta interna sin la raíz común")
			}
		})
	}
}

func TestInstallBuildWithWrongSHA256LeavesNothing(t *testing.T) {
	env, _ := testEnvironment(t)
	archive := tarGzOf(t, "llama-b1/", map[string]string{"llama-server": "x"})
	name := "llama-b1-bin-ubuntu-x64.tar.gz"
	server := serveFile(t, "/ggml-org/llama.cpp/releases/download/b1/"+name, archive)
	b := llamaBuild{OS: "linux", Accel: "cpu", Name: name, Size: int64(len(archive)), SHA256: strings.Repeat("0", 64)}
	_, err := installBuild(env.home, b, "b1", llamaSystem{githubHost: server.URL, client: server.Client()}, &recordingUI{})
	if err == nil || !strings.Contains(err.Error(), "sha256") {
		t.Fatalf("esperaba error de sha256: %v", err)
	}
	if fileExists(filepath.Join(llamaDir(env.home), "cpu")) {
		t.Error("no debería quedar la build")
	}
}

func TestExtractRejectsPathsOutsideTheFolder(t *testing.T) {
	dir := t.TempDir()
	archive := filepath.Join(dir, "bad.zip")
	if err := os.WriteFile(archive, zipOf(t, map[string]string{"../evil.txt": "x"}), 0o644); err != nil {
		t.Fatal(err)
	}
	if err := extract(archive, filepath.Join(dir, "out")); err == nil {
		t.Fatal("una ruta con .. debería rechazarse")
	}
	if fileExists(filepath.Join(dir, "evil.txt")) {
		t.Fatal("se escribió fuera de la carpeta")
	}
}

// sessionsEnv prepara un servicio con un servidor de modelos local, una calibración falsa y
// una tarea programada que solo se anota.
func sessionsEnv(t *testing.T, calibrated string) (*ManagerService, *fakeMemory, *[][]string, string) {
	t.Helper()
	env, _ := testEnvironment(t)
	model := []byte("gguf falso")
	revision := "abc"
	modelName := "gemma-test.gguf"
	server := serveFile(t, "/org/gemma/resolve/"+revision+"/"+modelName, model)
	catalog := llamaCatalog{Tag: "b1", Build: 1, Models: []llamaModel{{model: model_(modelName, revision, model), Title: "Gemma de prueba", MemoryGB: 1}}}
	env.llama = fakeSystem(catalog, "linux", "amd64", false)
	env.llama.hfHost = server.URL
	env.llama.client = server.Client()
	fake := &fakeMemory{}
	runner := fake.runner()
	runner.long = func(_ string, args ...string) ([]byte, error) {
		fake.calls = append(fake.calls, args)
		return []byte(calibrated), nil
	}
	env.cli = runner
	var system [][]string
	env.schedule = scheduler{goos: "linux", home: env.home, userHome: env.userHome,
		system: func(name string, args ...string) error {
			system = append(system, append([]string{name}, args...))
			return nil
		}}
	llamaServer := filepath.Join(env.userHome, "bin", "llama-server")
	writeText(t, llamaServer, "x")
	return newManagerService(env, func(string, any) {}), fake, &system, llamaServer
}

func TestPlanPutsTheOwnBuildWithTheProposedAccelerationFirst(t *testing.T) {
	s, _, _, _ := sessionsEnv(t, "")
	c, _ := loadLlamaCatalog()
	s.env.llama = fakeSystem(c, "linux", "amd64", true)
	writeText(t, filepath.Join(llamaDir(s.env.home), "cpu", "llama-server"), "x")
	writeText(t, filepath.Join(llamaDir(s.env.home), "vulkan", "llama-server"), "x")
	plan, err := s.SessionsPlan()
	if err != nil {
		t.Fatal(err)
	}
	if len(plan.Found) != 2 || filepath.Base(filepath.Dir(plan.Found[0].Path)) != "vulkan" || plan.Build.Accel != "vulkan" {
		t.Fatalf("plan: %+v", plan)
	}
	if len(plan.Models) != 2 || plan.Models[0].Present || plan.Recommended.Model != plan.Models[0].Name || plan.Recommended.Reason != reasonNoGPU {
		t.Errorf("modelos: %+v, recomendado %+v", plan.Models, plan.Recommended)
	}
	s.env.llama.hardware = func() hardware { return hardware{ram: 32 * gib, vram: 16 * gib} }
	if plan, _ = s.SessionsPlan(); plan.Recommended.Model != plan.Models[1].Name {
		t.Errorf("con una GPU de 16 GB conviene el grande: %+v", plan.Recommended)
	}
}

func TestEnableDownloadsTheModelCalibratesWritesTheConfigAndSchedules(t *testing.T) {
	calibrated := `{"trials":[{"args":["-ngl","99","-ub","256","-fa","off"],"ok":false,"read":null,"write":null,"seconds":3,"error":"ErrorDeviceLost"},
		{"args":["-ngl","99","-ub","64","-fa","off"],"ok":true,"read":110,"write":3.1,"seconds":40,"error":null}],
		"chosen":["-ngl","99","-ub","64","-fa","off"]}`
	s, fake, system, server := sessionsEnv(t, calibrated)
	if err := s.SessionsEnable(server, "gemma-test", 30); err != nil {
		t.Fatal(err)
	}
	model := filepath.Join(s.env.home, "models", "gemma-test", "gemma-test.gguf")
	if readText(t, model) != "gguf falso" {
		t.Fatal("el modelo no quedó descargado")
	}
	call := fake.calls[len(fake.calls)-1]
	if !slices.Equal(call[:2], []string{"memory", "sessions-calibrate"}) || !slices.Contains(call, model) {
		t.Fatalf("calibración pedida mal: %v", call)
	}
	cfg := readText(t, unicornConfigPath(s.env.home))
	for _, want := range []string{"enabled = true", "-ub", "'64'", "gemma-test.gguf"} {
		if !strings.Contains(cfg, want) {
			t.Errorf("unicorn.toml sin %q:\n%s", want, cfg)
		}
	}
	timer := readText(t, filepath.Join(s.env.userHome, ".config", "systemd", "user", "unicorn-sessions.timer"))
	if !strings.Contains(timer, "OnUnitActiveSec=30min") {
		t.Errorf("timer: %s", timer)
	}
	if !slices.ContainsFunc(*system, func(c []string) bool { return slices.Contains(c, "enable") }) {
		t.Errorf("no se habilitó el timer: %v", *system)
	}
	setup := readSessionsSetup(s.env.home)
	if setup.Interval != 30 || len(setup.Calibration.Trials) != 2 {
		t.Errorf("setup: %+v", setup)
	}

	// personalizar y volver a lo calibrado
	if err := s.SessionsSetArgs("-ngl 0 -t 4"); err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(readText(t, unicornConfigPath(s.env.home)), "'-t'") {
		t.Error("no se guardaron los flags personalizados")
	}
	if err := s.SessionsResetArgs(); err != nil {
		t.Fatal(err)
	}
	if strings.Contains(readText(t, unicornConfigPath(s.env.home)), "'-t'") {
		t.Error("no volvió a lo calibrado")
	}
}

func TestChangingTheModelKeepsTheOldOneIfTheNewOneFails(t *testing.T) {
	ok := `{"trials":[{"args":["-ngl","99"],"ok":true,"read":100,"write":4.5,"seconds":4,"error":null}],"chosen":["-ngl","99"]}`
	s, _, _, server := sessionsEnv(t, ok)
	if err := s.SessionsEnable(server, "gemma-test", 15); err != nil {
		t.Fatal(err)
	}
	old := readSessionsConfig(s.env.home).model
	// 6.000 / 100 + 450 / 4,5
	if got := readSessionsSetup(s.env.home).Calibration.blockSeconds(); got != 160 {
		t.Fatalf("segundos por bloque: %v", got)
	}
	// la descarga del nuevo falla: el servidor de prueba no lo tiene
	big := llamaModel{model: model_("big.gguf", "abc", []byte("grande")), Title: "Grande"}
	s.env.llama.catalog.Models = append(s.env.llama.catalog.Models, big)
	if err := s.SessionsSetModel("big"); err == nil {
		t.Fatal("esperaba el fallo de la descarga")
	}
	if cfg := readSessionsConfig(s.env.home); !cfg.enabled || cfg.model != old {
		t.Fatalf("debería seguir el anterior: %+v", cfg)
	}
	// ya descargado, cambia y conserva el archivo anterior
	writeText(t, big.path(s.env.home), "grande")
	if err := s.SessionsSetModel("big"); err != nil {
		t.Fatal(err)
	}
	if cfg := readSessionsConfig(s.env.home); cfg.model != big.path(s.env.home) || !fileExists(old) {
		t.Fatalf("%+v", cfg)
	}
	if err := s.SessionsSetModel("otro"); err == nil {
		t.Fatal("un modelo desconocido es un error")
	}
}

func TestChangingTheModelWithoutAnEngineIsAnError(t *testing.T) {
	s, _, _, _ := sessionsEnv(t, "")
	if err := writeSessions(s.env.home, func(t map[string]any) { t["enabled"] = true }); err != nil {
		t.Fatal(err)
	}
	if err := s.SessionsSetModel("gemma-test"); err == nil {
		t.Fatal("sin llama-server no se cambia nada: tiene que decirlo")
	}
}

func TestStatusProposesTheLighterModelOnlyWhenTheHeavyOneIsSlow(t *testing.T) {
	s, fake, _, _ := sessionsEnv(t, "")
	big := llamaModel{model: model_("big.gguf", "abc", []byte("grande")), Title: "Grande"}
	s.env.llama.catalog.Models = append(s.env.llama.catalog.Models, big)
	light := s.env.llama.catalog.Models[0]
	for _, tc := range []struct {
		model llamaModel
		read  float64
		want  string
	}{{big, 10, light.Title}, {big, 1000, ""}, {light, 10, ""}} {
		args, write := []string{"-ngl", "0"}, 10.0
		setup := sessionsSetup{Interval: 15, Calibration: calibration{Chosen: args,
			Trials: []CalibrationTrial{{Args: args, OK: true, Read: &tc.read, Write: &write}}}}
		if err := writeSessionsSetup(s.env.home, setup); err != nil {
			t.Fatal(err)
		}
		fake.reply = map[string]string{"sessions-status": `{"enabled":true,"model":` + jsonString(tc.model.path(s.env.home)) +
			`,"last_run":{"engines":{"groq":3,"local":1}}}`}
		status, err := s.SessionsStatus()
		if err != nil {
			t.Fatal(err)
		}
		if status.LighterModel != tc.want || status.ModelTitle != tc.model.Title {
			t.Errorf("%s a %v t/s: %q", tc.model.Title, tc.read, status.LighterModel)
		}
		if engines := status.LastRun.Engines; engines["Groq"] != 3 || engines["local"] != 1 || len(engines) != 2 {
			t.Errorf("bloques por proveedor: %v", engines)
		}
	}
}

func TestEnableFailsWhenNoConfigurationWorksAndLeavesItOff(t *testing.T) {
	s, _, system, server := sessionsEnv(t, `{"trials":[{"args":["-ngl","0"],"ok":false,"read":null,"write":null,"seconds":1,"error":"boom"}],"chosen":null}`)
	if err := s.SessionsEnable(server, "gemma-test", 15); err == nil {
		t.Fatal("esperaba error")
	}
	if readSessionsConfig(s.env.home).enabled || len(*system) != 0 {
		t.Fatal("no debería activarse ni programarse")
	}
}

func TestStatusTurnsItOffWhenTheModelIsMissingAndKeepsTheData(t *testing.T) {
	s, fake, _, _ := sessionsEnv(t, "")
	if err := writeSessions(s.env.home, func(t map[string]any) { t["enabled"] = true; t["budget_mb"] = 700 }); err != nil {
		t.Fatal(err)
	}
	timer := filepath.Join(s.env.userHome, ".config", "systemd", "user", "unicorn-sessions.timer")
	writeText(t, timer, "x")
	db := filepath.Join(s.env.home, "memory", "sessions.db")
	writeText(t, db, "datos")
	fake.reply = map[string]string{"sessions-status": `{"enabled":true,"server":"/x/llama-server","model":"/x/m.gguf",
		"args":[],"missing":"model not found","budget_mb":700,"size_bytes":0,"projects":[],"running":null,"last_run":null}`}
	status, err := s.SessionsStatus()
	if err != nil {
		t.Fatal(err)
	}
	if status.Enabled || !status.DisabledNow || *status.Missing != "model not found" {
		t.Fatalf("estado: %+v", status)
	}
	if readSessionsConfig(s.env.home).enabled || fileExists(timer) {
		t.Fatal("debería quedar desactivada y sin tarea")
	}
	if !fileExists(db) || !strings.Contains(readText(t, unicornConfigPath(s.env.home)), "budget_mb = 700") {
		t.Fatal("los datos y el resto de [sessions] deberían quedar")
	}
}

func TestSchedulerCommandsPerSystem(t *testing.T) {
	var calls [][]string
	record := func(name string, args ...string) error {
		calls = append(calls, append([]string{name}, args...))
		if name == "schtasks" && args[0] == "/Query" {
			return errors.New("not found")
		}
		return nil
	}
	home, user := t.TempDir(), t.TempDir()

	win := scheduler{goos: "windows", home: home, userHome: user, system: record}
	if err := win.install(15); err != nil {
		t.Fatal(err)
	}
	if create := strings.Join(calls[0], " "); !strings.Contains(create, "/XML") || fileExists(calls[0][len(calls[0])-1]) {
		t.Errorf("schtasks crea desde un XML que después se borra: %s", create)
	}
	task := windowsTask(filepath.Join(home, "bin", "unicorn-manager.exe"), 15)
	for _, want := range []string{"<Interval>PT15M</Interval>", "<DisallowStartIfOnBatteries>false", "<StopIfGoingOnBatteries>false",
		"<StartWhenAvailable>true", "<Arguments>" + sessionsFlag + "</Arguments>", "unicorn-manager.exe</Command>",
		// más que la corrida más larga (30 min + 2 h con la PC inactiva + el bloque en curso)
		"<ExecutionTimeLimit>PT3H</ExecutionTimeLimit>"} {
		if !strings.Contains(task, want) {
			t.Errorf("a la tarea de Windows le falta %s", want)
		}
	}
	calls = nil
	if err := win.remove(); err != nil || len(calls) != 1 {
		t.Errorf("sin tarea, quitar solo consulta: %v %v", err, calls)
	}

	mac := scheduler{goos: "darwin", home: home, userHome: user, uid: 501, system: record}
	if err := mac.install(60); err != nil {
		t.Fatal(err)
	}
	plist := readText(t, mac.launchAgentPath())
	if !strings.Contains(plist, "<integer>3600</integer>") || !strings.Contains(plist, "<string>sessions</string>") {
		t.Errorf("plist: %s", plist)
	}
	if err := mac.remove(); err != nil || fileExists(mac.launchAgentPath()) {
		t.Errorf("no se quitó el LaunchAgent: %v", err)
	}

	linux := scheduler{goos: "linux", home: home, userHome: user, system: record}
	if err := linux.remove(); err != nil {
		t.Errorf("quitar sin tarea no es error: %v", err)
	}
}

func TestWhileAwayIsSavedWithoutTouchingTheRestOfSessions(t *testing.T) {
	s, _, _, _ := sessionsEnv(t, "")
	if err := writeSessions(s.env.home, func(t map[string]any) { t["budget_mb"] = 700 }); err != nil {
		t.Fatal(err)
	}
	if err := s.SessionsSetWhileAway(false); err != nil {
		t.Fatal(err)
	}
	text := readText(t, unicornConfigPath(s.env.home))
	if !strings.Contains(text, "while_away = false") || !strings.Contains(text, "budget_mb = 700") {
		t.Fatalf("[sessions] debería tener while_away y conservar el resto:\n%s", text)
	}
}

func TestUninstallRemovesTheScheduledTask(t *testing.T) {
	env, _ := testEnvironment(t)
	env.schedule = scheduler{goos: "linux", home: env.home, userHome: env.userHome, system: func(string, ...string) error { return nil }}
	timer := filepath.Join(env.userHome, ".config", "systemd", "user", "unicorn-sessions.timer")
	writeText(t, timer, "x")
	if err := os.MkdirAll(binDir(env.home), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := uninstall(env, UninstallKeep{}, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	if fileExists(timer) {
		t.Fatal("la tarea debería quitarse al desinstalar")
	}
}

// ---- ayudas ----

func fakeSystem(c llamaCatalog, goos, goarch string, vulkan bool) llamaSystem {
	return llamaSystem{catalog: c, goos: goos, goarch: goarch, hasVulkan: func() bool { return vulkan }, hardware: func() hardware { return hardware{} },
		lookPath: func(string) (string, error) { return "", errors.New("no") },
		build:    func(string) int { return c.Build }}
}

func model_(name, revision string, data []byte) model {
	return model{Name: strings.TrimSuffix(name, ".gguf"), Repo: "org/gemma", Revision: revision,
		Files: []modelFile{{Name: name, Size: int64(len(data)), SHA256: sha(data)}}}
}

func serveFile(t *testing.T, path string, data []byte) *httptest.Server {
	t.Helper()
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path != path {
			http.NotFound(w, r)
			return
		}
		w.Write(data)
	}))
	t.Cleanup(server.Close)
	return server
}

func sha(data []byte) string {
	sum := sha256.Sum256(data)
	return hex.EncodeToString(sum[:])
}

func zipOf(t *testing.T, files map[string]string) []byte {
	t.Helper()
	var buf bytes.Buffer
	w := zip.NewWriter(&buf)
	for name, content := range files {
		f, err := w.Create(name)
		if err != nil {
			t.Fatal(err)
		}
		f.Write([]byte(content))
	}
	if err := w.Close(); err != nil {
		t.Fatal(err)
	}
	return buf.Bytes()
}

func tarGzOf(t *testing.T, root string, files map[string]string) []byte {
	t.Helper()
	var buf bytes.Buffer
	gz := gzip.NewWriter(&buf)
	tw := tar.NewWriter(gz)
	tw.WriteHeader(&tar.Header{Name: root, Typeflag: tar.TypeDir, Mode: 0o755})
	for name, content := range files {
		tw.WriteHeader(&tar.Header{Name: root + name, Typeflag: tar.TypeReg, Mode: 0o755, Size: int64(len(content))})
		tw.Write([]byte(content))
	}
	tw.Close()
	gz.Close()
	return buf.Bytes()
}

// Los errores que llegan a la ventana salen en el idioma elegido.
func TestSessionsErrorsUseTheChosenLanguage(t *testing.T) {
	s, _, _ := testService(t)
	for _, lang := range []struct {
		code language
		want string
	}{{spanish, "el intervalo tiene que ser"}, {english, "the interval must be"}} {
		if _, err := writeUnicornConfig(s.env.home, lang.code); err != nil {
			t.Fatal(err)
		}
		if err := s.SessionsSetInterval(7); err == nil || !strings.Contains(err.Error(), lang.want) {
			t.Fatalf("%s: error %v", lang.code, err)
		}
	}
}
