package main

import (
	"archive/tar"
	"archive/zip"
	"bytes"
	"compress/gzip"
	_ "embed"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"runtime"
	"slices"
	"strconv"
	"strings"
)

// La memoria de sesiones usa `llama-server` (llama.cpp) con un único modelo: Gemma 4 E4B
// Q5_K_M (elegido en el paso 00 del spec de memoria de sesiones). El catálogo fija la versión
// de llama.cpp, cada build con su tamaño y sha256, y la revisión del modelo en Hugging Face.

const githubURL = "https://github.com"

//go:embed llama.json
var llamaJSON []byte

type llamaCatalog struct {
	Tag    string       `json:"tag"`
	Build  int          `json:"build"`
	Builds []llamaBuild `json:"builds"`
	Model  model        `json:"model"`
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
		lookPath: exec.LookPath, build: serverBuild, githubHost: githubURL, hfHost: huggingFaceURL,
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
}

// findServers busca `llama-server` en <home>/llama, en el PATH y en las rutas habituales de
// winget y Homebrew, sin repetir.
func findServers(home string, sys llamaSystem, getenv func(string) string, catalogBuild int) []LlamaServer {
	name := serverName(sys.goos)
	var candidates []string
	own, _ := filepath.Glob(filepath.Join(llamaDir(home), "*", name))
	candidates = append(candidates, own...)
	if p, err := sys.lookPath(name); err == nil {
		candidates = append(candidates, p)
	}
	switch sys.goos {
	case "windows":
		if local := getenv("LOCALAPPDATA"); local != "" {
			candidates = append(candidates, filepath.Join(local, "Microsoft", "WinGet", "Links", name))
		}
	case "darwin":
		candidates = append(candidates, "/opt/homebrew/bin/"+name, "/usr/local/bin/"+name)
	}
	seen := map[string]bool{}
	var out []LlamaServer
	for _, c := range candidates {
		abs, err := filepath.Abs(c)
		if err != nil || seen[strings.ToLower(abs)] || !fileExists(abs) {
			continue
		}
		seen[strings.ToLower(abs)] = true
		build := sys.build(abs)
		out = append(out, LlamaServer{Path: abs, Build: build, Old: build > 0 && build < catalogBuild,
			Own: insideDir(abs, llamaDir(home))})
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

// extract abre un .zip o un .tar.gz en dir, sin la carpeta raíz común si la hay (los .tar.gz
// de llama.cpp traen llama-bNNNN/).
func extract(archive, dir string) error {
	entries, done, err := readArchive(archive)
	if err != nil {
		return err
	}
	defer done()
	for _, e := range entries {
		if unsafeName(e.name) {
			return fmt.Errorf("ruta fuera del archivo: %s", e.name)
		}
	}
	prefix := commonRoot(entries)
	for _, e := range entries {
		name := strings.TrimPrefix(e.name, prefix)
		if name == "" {
			continue
		}
		target := filepath.Join(dir, filepath.FromSlash(name))
		if !insideDir(target, dir) {
			return fmt.Errorf("ruta fuera del archivo: %s", e.name)
		}
		if err := e.write(target); err != nil {
			return err
		}
	}
	return nil
}

// archiveEntry es un archivo, carpeta o enlace del paquete.
type archiveEntry struct {
	name  string
	write func(target string) error
}

// readArchive devuelve las entradas y con qué cerrar el paquete cuando se terminó de escribir.
func readArchive(path string) ([]archiveEntry, func(), error) {
	if strings.HasSuffix(path, ".zip") {
		return readZip(path)
	}
	entries, err := readTarGz(path)
	return entries, func() {}, err
}

func readZip(path string) ([]archiveEntry, func(), error) {
	r, err := zip.OpenReader(path)
	if err != nil {
		return nil, nil, err
	}
	var out []archiveEntry
	for _, f := range r.File {
		f := f
		out = append(out, archiveEntry{name: f.Name, write: func(target string) error {
			if f.FileInfo().IsDir() {
				return os.MkdirAll(target, 0o755)
			}
			in, err := f.Open()
			if err != nil {
				return err
			}
			defer in.Close()
			return writeEntry(target, in, f.Mode())
		}})
	}
	return out, func() { r.Close() }, nil
}

// readTarGz lee el paquete entero a memoria (unos 40 MB): tar no se puede recorrer dos veces.
func readTarGz(path string) ([]archiveEntry, error) {
	in, err := os.Open(path)
	if err != nil {
		return nil, err
	}
	defer in.Close()
	gz, err := gzip.NewReader(in)
	if err != nil {
		return nil, err
	}
	tr := tar.NewReader(gz)
	var out []archiveEntry
	for {
		h, err := tr.Next()
		if errors.Is(err, io.EOF) {
			return out, nil
		}
		if err != nil {
			return nil, err
		}
		switch h.Typeflag {
		case tar.TypeDir:
			out = append(out, archiveEntry{name: h.Name, write: func(t string) error { return os.MkdirAll(t, 0o755) }})
		case tar.TypeReg:
			data, err := io.ReadAll(tr)
			if err != nil {
				return nil, err
			}
			mode := os.FileMode(h.Mode)
			out = append(out, archiveEntry{name: h.Name, write: func(t string) error {
				return writeEntry(t, bytes.NewReader(data), mode)
			}})
		case tar.TypeSymlink:
			// las bibliotecas de Linux y macOS vienen con enlaces (libllama.so → libllama.so.0)
			link := h.Linkname
			if filepath.IsAbs(link) || strings.Contains(link, "..") {
				return nil, fmt.Errorf("enlace inseguro: %s → %s", h.Name, link)
			}
			out = append(out, archiveEntry{name: h.Name, write: func(t string) error {
				if err := os.MkdirAll(filepath.Dir(t), 0o755); err != nil {
					return err
				}
				return os.Symlink(link, t)
			}})
		}
	}
}

func writeEntry(target string, in io.Reader, mode os.FileMode) error {
	if err := os.MkdirAll(filepath.Dir(target), 0o755); err != nil {
		return err
	}
	out, err := os.OpenFile(target, os.O_CREATE|os.O_WRONLY|os.O_TRUNC, mode.Perm()|0o600)
	if err != nil {
		return err
	}
	if _, err := io.Copy(out, in); err != nil {
		out.Close()
		return err
	}
	return out.Close()
}

// unsafeName: una ruta absoluta o con «..» escribiría fuera de la carpeta.
func unsafeName(name string) bool {
	if strings.HasPrefix(name, "/") || filepath.IsAbs(name) {
		return true
	}
	return slices.Contains(strings.Split(strings.ReplaceAll(name, `\`, "/"), "/"), "..")
}

// commonRoot es "carpeta/" si todas las entradas están dentro de esa carpeta.
func commonRoot(entries []archiveEntry) string {
	root := ""
	for i, e := range entries {
		first, _, nested := strings.Cut(e.name, "/")
		if !nested {
			return ""
		}
		if i == 0 {
			root = first
		} else if first != root {
			return ""
		}
	}
	if root == "" {
		return ""
	}
	return root + "/"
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
