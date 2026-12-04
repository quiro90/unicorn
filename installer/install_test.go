package main

import (
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"testing/fstest"

	"github.com/pelletier/go-toml/v2"
)

func TestInstallLeavesBinaryConfigAndPath(t *testing.T) {
	env, paths := testEnvironment(t)
	if err := install(Plan{Lang: english}, env, &recordingUI{}); err != nil {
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
	if err := install(Plan{Lang: spanish}, env, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	got := readText(t, unicornConfigPath(env.home))
	if !strings.Contains(got, "total_tokens = 900") || !strings.Contains(got, "language = 'es'") {
		t.Errorf("unicorn.toml:\n%s", got)
	}
}

func TestInstallCopiesTheInstaller(t *testing.T) {
	env, _ := testEnvironment(t)
	env.self = filepath.Join(t.TempDir(), "setup.exe")
	writeText(t, env.self, "instalador")
	if err := install(Plan{Lang: spanish}, env, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	if got := readText(t, filepath.Join(binDir(env.home), installerName())); got != "instalador" {
		t.Errorf("copia del instalador: %q", got)
	}
	// ejecutando la copia, no se copia sobre sí misma
	env.self = filepath.Join(binDir(env.home), installerName())
	if err := install(Plan{Lang: spanish}, env, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
}

func TestInstallTwiceKeepsPathSingle(t *testing.T) {
	env, paths := testEnvironment(t)
	for _, modify := range []bool{false, true} {
		if err := install(Plan{Lang: spanish, Modify: modify}, env, &recordingUI{}); err != nil {
			t.Fatal(err)
		}
	}
	if len(paths.dirs) != 1 {
		t.Fatalf("el PATH se duplicó: %v", paths.dirs)
	}
}

func TestInstallBinaryWithoutPayloadExplainsHowToBuild(t *testing.T) {
	_, err := installBinary(t.TempDir(), fstest.MapFS{"README.md": {Data: []byte("x")}})
	if err == nil || !strings.Contains(err.Error(), "build.ps1") {
		t.Fatalf("el error debería apuntar a build.ps1: %v", err)
	}
}

func TestRunYesInstalls(t *testing.T) {
	env, _ := testEnvironment(t)
	if err := run([]string{"--yes", "--plain"}, strings.NewReader(""), &strings.Builder{}, env); err != nil {
		t.Fatal(err)
	}
	if !fileExists(filepath.Join(env.home, "bin", binaryName())) {
		t.Fatal("falta el binario")
	}
	if !fileExists(filepath.Join(env.userHome, ".claude", "skills", "unicorn", "SKILL.md")) {
		t.Error("sin clientes detectados se instala Claude Code")
	}
}

func TestNoPathLeavesUserPathUntouched(t *testing.T) {
	env, paths := testEnvironment(t)
	if err := run([]string{"--yes", "--plain", "--no-path"}, strings.NewReader(""), &strings.Builder{}, env); err != nil {
		t.Fatal(err)
	}
	if len(paths.dirs) != 0 {
		t.Fatalf("--no-path modificó el PATH: %v", paths.dirs)
	}
}

func TestVersionFlag(t *testing.T) {
	env, _ := testEnvironment(t)
	var out strings.Builder
	if err := run([]string{"--version"}, strings.NewReader(""), &out, env); err != nil {
		t.Fatal(err)
	}
	if strings.TrimSpace(out.String()) != version {
		t.Fatalf("--version imprimió %q", out.String())
	}
}

func TestInstallAndUninstallStopTheEngineFirst(t *testing.T) {
	env, _ := testEnvironment(t)
	var calls []string
	env.stopEngine = func(home string) {
		_, err := os.Stat(filepath.Join(home, "bin", binaryName()))
		calls = append(calls, fmt.Sprintf("%s binario=%v", home, err == nil))
	}
	if err := install(Plan{Lang: english}, env, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	// antes de escribir el binario: todavía no existe
	if want := env.home + " binario=false"; len(calls) != 1 || calls[0] != want {
		t.Fatalf("install: %v, se esperaba %q", calls, want)
	}
	if err := uninstall(env, &recordingUI{}, true); err != nil {
		t.Fatal(err)
	}
	// antes de borrar <home>: el binario sigue ahí
	if want := env.home + " binario=true"; len(calls) != 2 || calls[1] != want {
		t.Fatalf("uninstall: %v, se esperaba %q", calls, want)
	}
}
