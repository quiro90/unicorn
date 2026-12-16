package main

import (
	"path/filepath"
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
