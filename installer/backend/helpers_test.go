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
	"testing/fstest"

	"github.com/zalando/go-keyring"
)

// fakePath registra las carpetas agregadas sin tocar el PATH real.
type fakePath struct{ dirs []string }

func (fake *fakePath) Add(dir string) (string, bool, error) {
	for _, existing := range fake.dirs {
		if existing == dir {
			return "fake", false, nil
		}
	}
	fake.dirs = append(fake.dirs, dir)
	return "fake", true, nil
}

func (fake *fakePath) Contains(dir string) bool { return slices.Contains(fake.dirs, dir) }

func (fake *fakePath) Remove(dir string) (string, bool, error) {
	before := len(fake.dirs)
	fake.dirs = slices.DeleteFunc(fake.dirs, func(existing string) bool { return existing == dir })
	return "fake", len(fake.dirs) != before, nil
}

// recordingUI guarda los mensajes.
type recordingUI struct{ messages []string }

var _ UI = (*recordingUI)(nil)

func (ui *recordingUI) Lang() language                { return spanish }
func (ui *recordingUI) Info(message string)           { ui.messages = append(ui.messages, message) }
func (ui *recordingUI) Warn(message string)           { ui.messages = append(ui.messages, message) }
func (ui *recordingUI) Progress(string, int64, int64) {}

func (ui *recordingUI) contains(part string) bool {
	for _, message := range ui.messages {
		if strings.Contains(message, part) {
			return true
		}
	}
	return false
}

// testEnvironment crea un entorno con home y userHome temporales y un payload falso.
func testEnvironment(t *testing.T) (environment, *fakePath) {
	t.Helper()
	keyring.MockInit() // almacén vacío para cada test
	paths := &fakePath{}
	return environment{
		home:     t.TempDir(),
		userHome: t.TempDir(),
		payload: fstest.MapFS{
			binaryName():  {Data: []byte("binario falso")},
			skillFileName: {Data: []byte(testSkill)},
			logoFileName:  {Data: []byte("logo falso")},
		},
		path:         paths,
		getenv:       func(string) string { return "" },
		models:       func(string, UI) error { return nil },
		stopEngine:   func(string) {},
		shortcutDir:  t.TempDir(),
		desktopDir:   t.TempDir(),
		launch:       func(string) error { return nil },
		startCleanup: func(string) error { return nil },
		version:      func(string) string { return "unicorn 0.0.0-test" },
		// sin binario real: `unicorn apis` no responde y la ventana ofrece solo la clave
		cli: cliRunner{run: func(_ string, args ...string) ([]byte, error) {
			if len(args) == 4 && args[3] == "--compatible" {
				return []byte("true"), nil
			}
			return nil, errors.New("sin binario")
		}},
		// sin comandos del sistema: una tarea programada nunca se crea de verdad
		schedule: scheduler{goos: "linux", system: func(string, ...string) error { return nil }},
		// sin CLIs de agentes reales: como si no estuvieran instaladas
		agentCLI: func(string, ...string) error { return errAgentCLIMissing },
	}, paths
}

// TestMain reemplaza el almacén seguro por uno en memoria: los tests nunca
// tocan el real.
func TestMain(m *testing.M) {
	keyring.MockInit()
	os.Exit(m.Run())
}

func readText(t *testing.T, path string) string {
	t.Helper()
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	return string(data)
}

func writeText(t *testing.T, path, content string) {
	t.Helper()
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(path, []byte(content), 0o644); err != nil {
		t.Fatal(err)
	}
}

// clientNamed es el cliente de la tabla con ese nombre.
func clientNamed(name string) Client { return clients[indexOfClient(name)] }

// savedKey es la clave guardada bajo id ("" si no hay); un error del almacén falla el test.
func savedKey(t *testing.T, id string) string {
	t.Helper()
	value, err := readKey(id)
	if err != nil {
		t.Fatal(err)
	}
	return value
}

// hasShortcut dice si existen los dos accesos directos (en macOS son carpetas .app).
func hasShortcut(env environment) bool {
	for _, file := range []string{shortcutFile(env), desktopShortcutFile(env)} {
		if _, err := os.Stat(file); err != nil {
			return false
		}
	}
	return true
}

// providersOf son los proveedores de una etapa, en orden.
func providersOf(s stage) []provider {
	var out []provider
	for _, p := range providers {
		if p.stage == s {
			out = append(out, p)
		}
	}
	return out
}

// profilesOf son los perfiles que State informa para el cliente name.
func profilesOf(state State, name string) []ProfileState {
	for _, c := range state.Clients {
		if c.Name == name {
			return c.Profiles
		}
	}
	return nil
}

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
