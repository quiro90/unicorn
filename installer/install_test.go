package main

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
	"testing/fstest"
)

func TestInstallLeavesBinaryConfigAndPath(t *testing.T) {
	env, paths := testEnvironment(t)
	plan := Plan{Lang: spanish, Scope: scopeUser, Skill: true, MCP: true, Engine: enginePotion}
	if err := install(plan, env, &recordingUI{}); err != nil {
		t.Fatal(err)
	}

	binary, err := os.ReadFile(filepath.Join(env.home, "bin", binaryName()))
	if err != nil || string(binary) != "binario falso" {
		t.Fatalf("binario inesperado: %q (%v)", binary, err)
	}
	got, err := readConfig(env.home)
	if err != nil || got["semantic"] != "potion" || got["embed_model"] != "models/potion-code-16m-v2" {
		t.Fatalf("config.toml inesperado: %v (%v)", got, err)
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

func TestInstallTwiceUpdatesAndKeepsPathSingle(t *testing.T) {
	env, paths := testEnvironment(t)
	if err := install(Plan{Lang: spanish, Engine: engineNone}, env, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	ui := &recordingUI{}
	if err := install(Plan{Lang: spanish, Engine: enginePotion}, env, ui); err != nil {
		t.Fatal(err)
	}
	if !ui.contains("Actualizando") || !ui.contains("none") || !ui.contains("potion") {
		t.Fatalf("falta el aviso de actualización: %v", ui.messages)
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

func TestRunYesEnginePotion(t *testing.T) {
	env, _ := testEnvironment(t)
	args := []string{"--yes", "--engine", "potion", "--project", t.TempDir()}
	if err := run(args, strings.NewReader(""), &strings.Builder{}, env); err != nil {
		t.Fatal(err)
	}
	if _, err := os.Stat(filepath.Join(env.home, "bin", binaryName())); err != nil {
		t.Fatal(err)
	}
	got, err := readConfig(env.home)
	if err != nil || got["semantic"] != "potion" || got["embed_model"] != "models/potion-code-16m-v2" {
		t.Fatalf("config.toml inesperado: %v (%v)", got, err)
	}
}

func TestNoPathLeavesUserPathUntouched(t *testing.T) {
	env, paths := testEnvironment(t)
	args := []string{"--yes", "--no-path", "--project", t.TempDir()}
	if err := run(args, strings.NewReader(""), &strings.Builder{}, env); err != nil {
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
