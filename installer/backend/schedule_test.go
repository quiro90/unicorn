package main

import (
	"errors"
	"os"
	"path/filepath"
	"testing"
)

// TestLegacySchedulerDetectsAndRemoves: la tarea que dejó una versión anterior se detecta y se
// quita en cada sistema; si no está, quitarla no es un error.
func TestLegacySchedulerDetectsAndRemoves(t *testing.T) {
	var calls [][]string
	present := false
	record := func(name string, args ...string) error {
		calls = append(calls, append([]string{name}, args...))
		if name == "schtasks" && args[0] == "/Query" && !present {
			return errors.New("not found")
		}
		return nil
	}
	user := t.TempDir()

	win := scheduler{goos: "windows", userHome: user, system: record}
	if win.installed() {
		t.Fatal("sin tarea no se detecta")
	}
	calls = nil
	if err := win.remove(); err != nil || len(calls) != 1 {
		t.Errorf("sin tarea, quitar solo consulta: %v %v", err, calls)
	}
	present, calls = true, nil
	if err := win.remove(); err != nil || len(calls) != 2 || calls[1][1] != "/Delete" || calls[1][4] != taskName {
		t.Errorf("con tarea, se borra: %v %v", err, calls)
	}

	mac := scheduler{goos: "darwin", userHome: user, uid: 501, system: record}
	writeText(t, mac.launchAgentPath(), "plist")
	if !mac.installed() {
		t.Fatal("el LaunchAgent no se detectó")
	}
	if err := mac.remove(); err != nil || fileExists(mac.launchAgentPath()) {
		t.Errorf("no se quitó el LaunchAgent: %v", err)
	}

	linux := scheduler{goos: "linux", userHome: user, system: record}
	if err := linux.remove(); err != nil {
		t.Errorf("quitar sin tarea no es error: %v", err)
	}
}

// TestUninstallRemovesTheLegacyTaskOnlyWhenAsked: la tarea vieja queda salvo que se elija borrar
// los restos de versiones anteriores.
func TestUninstallRemovesTheLegacyTaskOnlyWhenAsked(t *testing.T) {
	for _, clean := range []bool{false, true} {
		env, _ := testEnvironment(t)
		env.schedule = scheduler{goos: "linux", userHome: env.userHome, system: func(string, ...string) error { return nil }}
		timer := filepath.Join(env.userHome, ".config", "systemd", "user", systemdUnit+".timer")
		writeText(t, timer, "x")
		if err := os.MkdirAll(binDir(env.home), 0o755); err != nil {
			t.Fatal(err)
		}
		if !mustPreview(t, env).LegacyTask {
			t.Fatal("la vista previa no informa la tarea vieja")
		}
		if err := uninstall(env, UninstallKeep{CleanLegacy: clean}, &recordingUI{}); err != nil {
			t.Fatal(err)
		}
		if fileExists(timer) == clean {
			t.Errorf("limpiar restos %v: la tarea quedó %v", clean, fileExists(timer))
		}
	}
}

func mustPreview(t *testing.T, env environment) UninstallPreview {
	t.Helper()
	preview, err := previewUninstall(env)
	if err != nil {
		t.Fatal(err)
	}
	return preview
}
