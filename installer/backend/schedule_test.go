package main

import (
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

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
