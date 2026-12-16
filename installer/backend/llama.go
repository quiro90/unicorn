package main

import (
	_ "embed"
	"encoding/json"
	"fmt"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"runtime"
	"strconv"
	"strings"
	"sync"
	"time"
)

// La memoria de sesiones usa `llama-server` (llama.cpp) con uno de los modelos del catálogo: Gemma 4
// E4B, el predeterminado, o 12B, más pesado. El catálogo fija la versión de llama.cpp, cada build con
// su tamaño y sha256, y la revisión de cada modelo en Hugging Face.

const githubURL = "https://github.com"

//go:embed llama.json
var llamaJSON []byte

type llamaCatalog struct {
	Tag    string       `json:"tag"`
	Build  int          `json:"build"`
	Builds []llamaBuild `json:"builds"`
	// Models va del más liviano (el predeterminado) al más pesado.
	Models []llamaModel `json:"models"`
}

// llamaModel es un modelo de la memoria de sesiones, de un solo archivo GGUF.
type llamaModel struct {
	model
	// Title es su nombre visible y MemoryGB, lo que ocupa en uso, aproximado.
	Title    string `json:"title"`
	MemoryGB int    `json:"memory_gb"`
}

func (m llamaModel) path(home string) string { return filepath.Join(m.dir(home), m.Files[0].Name) }

// modelNamed es el modelo name del catálogo.
func (c llamaCatalog) modelNamed(name string) (llamaModel, bool) {
	for _, m := range c.Models {
		if m.Name == name {
			return m, true
		}
	}
	return llamaModel{}, false
}

// modelAt es el modelo del catálogo que está en path (el de [sessions] model).
func (c llamaCatalog) modelAt(home, path string) (llamaModel, bool) {
	for _, m := range c.Models {
		if path != "" && filepath.Dir(path) == m.dir(home) {
			return m, true
		}
	}
	return llamaModel{}, false
}

// llamaBuild es un archivo de los releases de ggml-org/llama.cpp para un sistema.
type llamaBuild struct {
	OS     string `json:"os"`
	Arch   string `json:"arch"`
	Accel  string `json:"accel"` // vulkan, cpu o metal
	Name   string `json:"name"`
	Size   int64  `json:"size"`
	SHA256 string `json:"sha256"`
}

func loadLlamaCatalog() (llamaCatalog, error) {
	var c llamaCatalog
	if err := json.Unmarshal(llamaJSON, &c); err != nil {
		return c, fmt.Errorf("catálogo de llama.cpp inválido: %w", err)
	}
	return c, nil
}

// llamaSystem es lo que se mira del equipo para elegir y encontrar `llama-server`; los tests
// lo reemplazan.
type llamaSystem struct {
	catalog      llamaCatalog
	goos, goarch string
	// hasVulkan dice si hay un controlador Vulkan (sirve para NVIDIA, AMD e Intel).
	hasVulkan func() bool
	lookPath  func(string) (string, error)
	// hardware es la memoria del equipo, para recomendar el modelo.
	hardware func() hardware
	// build es el número de build que informa `llama-server --version` (0 si no se sabe).
	build func(bin string) int
	// githubHost y hfHost son de donde se descarga; los tests los apuntan a 127.0.0.1.
	githubHost, hfHost string
	client             *http.Client
}

func defaultLlamaSystem(getenv func(string) string) llamaSystem {
	// el catálogo viene embebido y un test comprueba que se lee
	catalog, _ := loadLlamaCatalog()
	return llamaSystem{catalog: catalog, goos: runtime.GOOS, goarch: runtime.GOARCH, hasVulkan: func() bool { return vulkanPresent(getenv) },
		hardware: detectHardware, lookPath: exec.LookPath, build: cachedBuild(serverBuild), githubHost: githubURL, hfHost: huggingFaceURL,
		client: http.DefaultClient}
}

// pick es la build para este equipo: con Vulkan si hay controlador (en macOS, la de Metal).
func (c llamaCatalog) pick(sys llamaSystem) (llamaBuild, bool) {
	accel := "cpu"
	switch {
	case sys.goos == "darwin" && sys.goarch == "arm64":
		accel = "metal"
	case sys.goos != "darwin" && sys.hasVulkan():
		accel = "vulkan"
	}
	for _, b := range c.Builds {
		if b.OS == sys.goos && b.Arch == sys.goarch && b.Accel == accel {
			return b, true
		}
	}
	return llamaBuild{}, false
}

// LlamaServer es un `llama-server` encontrado en el equipo.
type LlamaServer struct {
	Path  string `json:"path"`
	Build int    `json:"build"`
	// Old: más viejo que el del catálogo (puede no conocer el modelo).
	Old bool `json:"old"`
	// Own: lo bajó Unicorn (está en <home>/llama).
	Own bool `json:"own"`
	// Accel: vulkan, cpu o metal en las builds propias (el nombre de su carpeta); "" en las
	// externas, porque averiguarlo obligaría a lanzar el servidor.
	Accel string `json:"accel"`
	// Origin: dónde se encontró (unicorn, path, winget, homebrew o custom si se eligió a mano).
	Origin string `json:"origin"`
}

// Orígenes de un `llama-server`.
const (
	originUnicorn  = "unicorn"
	originPath     = "path"
	originWinget   = "winget"
	originHomebrew = "homebrew"
	originCustom   = "custom"
)

type serverCandidate struct{ path, origin string }

// findServers busca `llama-server` en <home>/llama, en el PATH y en las rutas habituales de
// winget y Homebrew, sin repetir.
func findServers(home string, sys llamaSystem, getenv func(string) string, catalogBuild int) []LlamaServer {
	name := serverName(sys.goos)
	var candidates []serverCandidate
	own, _ := filepath.Glob(filepath.Join(llamaDir(home), "*", name))
	for _, p := range own {
		candidates = append(candidates, serverCandidate{p, originUnicorn})
	}
	if p, err := sys.lookPath(name); err == nil {
		candidates = append(candidates, serverCandidate{p, originPath})
	}
	switch sys.goos {
	case "windows":
		if local := getenv("LOCALAPPDATA"); local != "" {
			candidates = append(candidates, serverCandidate{filepath.Join(local, "Microsoft", "WinGet", "Links", name), originWinget})
		}
	case "darwin":
		candidates = append(candidates, serverCandidate{"/opt/homebrew/bin/" + name, originHomebrew},
			serverCandidate{"/usr/local/bin/" + name, originHomebrew})
	}
	seen := map[string]bool{}
	var out []LlamaServer
	for _, c := range candidates {
		abs, err := filepath.Abs(c.path)
		if err != nil || seen[strings.ToLower(abs)] || !fileExists(abs) {
			continue
		}
		seen[strings.ToLower(abs)] = true
		out = append(out, describeServer(home, sys, abs, c.origin, catalogBuild))
	}
	return out
}

// describeServer arma la ficha de un `llama-server` existente.
func describeServer(home string, sys llamaSystem, path, origin string, catalogBuild int) LlamaServer {
	build := sys.build(path)
	server := LlamaServer{Path: path, Build: build, Old: build > 0 && build < catalogBuild,
		Own: insideDir(path, llamaDir(home)), Origin: origin}
	if server.Own {
		// una build propia está siempre en <home>/llama/<accel>/
		server.Accel = filepath.Base(filepath.Dir(path))
		server.Origin = originUnicorn
	}
	return server
}

// buildsFor son las builds del catálogo para este sistema, una por aceleración.
func (c llamaCatalog) buildsFor(sys llamaSystem) []llamaBuild {
	var out []llamaBuild
	for _, b := range c.Builds {
		if b.OS == sys.goos && b.Arch == sys.goarch {
			out = append(out, b)
		}
	}
	return out
}

func llamaDir(home string) string { return filepath.Join(home, "llama") }

func serverName(goos string) string {
	if goos == "windows" {
		return "llama-server.exe"
	}
	return "llama-server"
}

// installBuild descarga la build verificada y la deja en <home>/llama/<accel>; devuelve la
// ruta de `llama-server`.
func installBuild(home string, b llamaBuild, tag string, sys llamaSystem, ui UI) (string, error) {
	dir := filepath.Join(llamaDir(home), b.Accel)
	if err := os.MkdirAll(llamaDir(home), 0o755); err != nil {
		return "", err
	}
	archive := filepath.Join(llamaDir(home), b.Name)
	url := fmt.Sprintf("%s/ggml-org/llama.cpp/releases/download/%s/%s", sys.githubHost, tag, b.Name)
	file := modelFile{Name: b.Name, Size: b.Size, SHA256: b.SHA256}
	text := ui.Lang().text
	ui.Info(fmt.Sprintf(text("Descargando llama.cpp %s (%s, %d MB)", "Downloading llama.cpp %s (%s, %d MB)"), tag, b.Accel, b.Size/bytesPerMB))
	if err := fetchVerified(sys.client, url, archive, file, b.Name, ui); err != nil {
		return "", err
	}
	defer os.Remove(archive)
	// se extrae al lado y se reemplaza entero: nunca queda una build mezclada
	staging := dir + ".new"
	os.RemoveAll(staging)
	if err := extract(archive, staging); err != nil {
		os.RemoveAll(staging)
		return "", fmt.Errorf(text("no se pudo extraer %s: %w", "could not extract %s: %w"), b.Name, err)
	}
	if err := os.RemoveAll(dir); err != nil {
		return "", err
	}
	if err := os.Rename(staging, dir); err != nil {
		return "", err
	}
	server := filepath.Join(dir, serverName(b.OS))
	if !fileExists(server) {
		return "", fmt.Errorf(text("%s no trae %s", "%s has no %s"), b.Name, serverName(b.OS))
	}
	return server, nil
}

// Las versiones nuevas dicen «build N»; las viejas, «version: N (commit)».
var (
	buildPattern   = regexp.MustCompile(`build (\d+)`)
	versionPattern = regexp.MustCompile(`version: (\d+) \(`)
)

// serverBuild corre `llama-server --version`.
func serverBuild(bin string) int {
	cmd := exec.Command(bin, "--version")
	hideWindow(cmd)
	out, _ := cmd.CombinedOutput()
	return parseBuild(string(out))
}

// cachedBuild recuerda la build de cada archivo mientras no cambie: el estado de la memoria de
// sesiones se pide cada pocos segundos durante una corrida y no conviene lanzar el servidor
// cada vez.
func cachedBuild(read func(string) int) func(string) int {
	type entry struct {
		mod   time.Time
		size  int64
		build int
	}
	var mu sync.Mutex
	cache := map[string]entry{}
	return func(bin string) int {
		info, err := os.Stat(bin)
		if err != nil {
			return 0
		}
		mu.Lock()
		e, ok := cache[bin]
		mu.Unlock()
		if ok && e.mod.Equal(info.ModTime()) && e.size == info.Size() {
			return e.build
		}
		build := read(bin)
		mu.Lock()
		cache[bin] = entry{info.ModTime(), info.Size(), build}
		mu.Unlock()
		return build
	}
}

func parseBuild(text string) int {
	m := buildPattern.FindStringSubmatch(text)
	if m == nil {
		m = versionPattern.FindStringSubmatch(text)
	}
	if m == nil {
		return 0
	}
	n, _ := strconv.Atoi(m[1])
	return n
}

// vulkanPresent busca el cargador de Vulkan del sistema.
func vulkanPresent(getenv func(string) string) bool {
	var candidates []string
	switch runtime.GOOS {
	case "windows":
		root := getenv("SystemRoot")
		if root == "" {
			root = `C:\Windows`
		}
		candidates = []string{filepath.Join(root, "System32", "vulkan-1.dll")}
	case "linux":
		for _, dir := range []string{"/usr/lib", "/usr/lib64", "/usr/lib/x86_64-linux-gnu", "/usr/lib/aarch64-linux-gnu"} {
			candidates = append(candidates, filepath.Join(dir, "libvulkan.so.1"))
		}
	}
	for _, c := range candidates {
		if fileExists(c) {
			return true
		}
	}
	return false
}
