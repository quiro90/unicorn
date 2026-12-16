package main

import (
	"path/filepath"
	"strings"
	"testing"
)

// installedEnv deja una build propia (vulkan) en uso y otro llama-server en el PATH.
func installedEnv(t *testing.T) (*ManagerService, string, string) {
	t.Helper()
	s, _, _, external := sessionsEnv(t, "")
	c, _ := loadLlamaCatalog()
	s.env.llama = fakeSystem(c, "linux", "amd64", true)
	s.env.llama.lookPath = func(string) (string, error) { return external, nil }
	own := filepath.Join(llamaDir(s.env.home), "vulkan", "llama-server")
	writeText(t, own, "x")
	writeText(t, filepath.Join(llamaDir(s.env.home), "vulkan", "libggml.so"), "lib")
	if err := writeSessions(s.env.home, func(t map[string]any) {
		t["enabled"] = true
		t["server"] = own
		t["model"] = "/m/gemma.gguf"
	}); err != nil {
		t.Fatal(err)
	}
	return s, own, external
}

func TestLlamaListShowsOriginAccelerationAndTheOneInUse(t *testing.T) {
	s, own, external := installedEnv(t)
	inv, err := s.LlamaList()
	if err != nil {
		t.Fatal(err)
	}
	if inv.InUse != own || len(inv.Servers) != 2 {
		t.Fatalf("inventario: %+v", inv)
	}
	first, second := inv.Servers[0], inv.Servers[1]
	if first.Path != own || first.Accel != "vulkan" || first.Origin != originUnicorn || !first.Own {
		t.Errorf("propio: %+v", first)
	}
	if second.Path != external || second.Accel != "" || second.Origin != originPath || second.Own {
		t.Errorf("externo: %+v", second)
	}
	var vulkan, cpu *LlamaBuildOption
	for i, b := range inv.Builds {
		switch b.Accel {
		case "vulkan":
			vulkan = &inv.Builds[i]
		case "cpu":
			cpu = &inv.Builds[i]
		}
	}
	if vulkan == nil || !vulkan.Recommended || !vulkan.Installed || cpu == nil || cpu.Recommended || cpu.Installed {
		t.Errorf("builds: %+v", inv.Builds)
	}
}

func TestStatusDescribesTheEngineInUse(t *testing.T) {
	s, own, _ := installedEnv(t)
	s.env.cli = (&fakeMemory{reply: map[string]string{"sessions-status": `{"enabled":true,"server":` + jsonString(own) +
		`,"model":"/m/gemma.gguf","args":[],"missing":null,"budget_mb":500,"size_bytes":0,"projects":[],"running":null,"last_run":null}`}}).runner()
	status, err := s.SessionsStatus()
	if err != nil {
		t.Fatal(err)
	}
	if status.Engine == nil || status.Engine.Path != own || status.Engine.Accel != "vulkan" || status.Engine.Origin != originUnicorn {
		t.Fatalf("motor: %+v", status.Engine)
	}
}

func TestLlamaRemoveNeverTouchesAServerUnicornDidNotInstall(t *testing.T) {
	s, _, external := installedEnv(t)
	if err := s.LlamaRemove(external); err == nil {
		t.Fatal("un llama-server externo no se borra")
	}
	if !fileExists(external) || !readSessionsConfig(s.env.home).enabled {
		t.Fatal("no debería cambiar nada")
	}
	if err := s.LlamaRemove(llamaDir(s.env.home)); err == nil {
		t.Fatal("la carpeta llama entera no es una build")
	}
}

func TestLlamaRemoveOfTheOneInUseTurnsSessionsOffAndKeepsTheNotes(t *testing.T) {
	s, own, _ := installedEnv(t)
	timer := filepath.Join(s.env.userHome, ".config", "systemd", "user", "unicorn-sessions.timer")
	writeText(t, timer, "x")
	db := filepath.Join(s.env.home, "memory", "sessions.db")
	writeText(t, db, "notas")
	if err := s.LlamaRemove(own); err != nil {
		t.Fatal(err)
	}
	cfg := readSessionsConfig(s.env.home)
	if cfg.enabled || cfg.server != "" || cfg.model == "" {
		t.Fatalf("[sessions]: %+v", cfg)
	}
	if fileExists(filepath.Join(llamaDir(s.env.home), "vulkan")) || fileExists(timer) || !fileExists(db) {
		t.Fatal("debería borrar la build entera y la tarea, y conservar las notas")
	}
}

func TestSessionsRemoveModelTurnsItOffAndDeletesTheModelFolder(t *testing.T) {
	s, own, _ := installedEnv(t)
	inUse, other := s.env.llama.catalog.Models[0], s.env.llama.catalog.Models[1]
	dir := inUse.dir(s.env.home)
	writeText(t, inUse.path(s.env.home), "gguf")
	writeText(t, other.path(s.env.home), "gguf")
	if err := writeSessions(s.env.home, func(t map[string]any) { t["model"] = inUse.path(s.env.home) }); err != nil {
		t.Fatal(err)
	}
	// borrar el que no se usa no desactiva nada
	if err := s.SessionsRemoveModel(other.Name); err != nil || !readSessionsConfig(s.env.home).enabled || fileExists(other.path(s.env.home)) {
		t.Fatalf("el modelo sin usar: %v", err)
	}
	if err := s.SessionsRemoveModel(inUse.Name); err != nil {
		t.Fatal(err)
	}
	cfg := readSessionsConfig(s.env.home)
	if cfg.enabled || cfg.model != "" || cfg.server != own || fileExists(dir) {
		t.Fatalf("[sessions]: %+v, carpeta %v", cfg, fileExists(dir))
	}
}

func TestLlamaDownloadInstallsTheRequestedAccelerationOnly(t *testing.T) {
	s, _, _ := installedEnv(t)
	archive := tarGzOf(t, "llama-b1/", map[string]string{"llama-server": "#!/bin/sh"})
	name := "llama-b1-bin-ubuntu-x64.tar.gz"
	server := serveFile(t, "/ggml-org/llama.cpp/releases/download/b1/"+name, archive)
	catalog := llamaCatalog{Tag: "b1", Build: 1, Builds: []llamaBuild{
		{OS: "linux", Arch: "amd64", Accel: "cpu", Name: name, Size: int64(len(archive)), SHA256: sha(archive)}}}
	s.env.llama = fakeSystem(catalog, "linux", "amd64", false)
	s.env.llama.githubHost = server.URL
	s.env.llama.client = server.Client()
	if err := s.LlamaDownload("cuda"); err == nil || !strings.Contains(err.Error(), "cuda") {
		t.Fatalf("una aceleración fuera del catálogo debería fallar: %v", err)
	}
	if err := s.LlamaDownload("cpu"); err != nil {
		t.Fatal(err)
	}
	if !fileExists(filepath.Join(llamaDir(s.env.home), "cpu", "llama-server")) {
		t.Fatal("no quedó la build de CPU")
	}
}

func jsonString(s string) string {
	return `"` + strings.ReplaceAll(s, `\`, `\\`) + `"`
}
