package main

import (
	"path/filepath"
	"slices"
	"strings"
	"testing"
)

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
	}{
		{big, 10, light.Title}, {big, 1000, ""}, {light, 10, ""},
		{big, 6000.0 / 255, ""}, // 255 s de lectura y 45 de escritura: justo el límite
		{big, 0, ""},            // sin medir no se propone nada
	} {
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
