package main

import (
	"crypto/sha256"
	"encoding/hex"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strings"
	"sync/atomic"
	"testing"
)

// answerUI responde las confirmaciones con answer y guarda las preguntas.
type answerUI struct {
	recordingUI
	answer    bool
	questions []string
}

func (ui *answerUI) Confirm(question string, _ bool) (bool, error) {
	ui.questions = append(ui.questions, question)
	return ui.answer, nil
}

func testCatalog(content string) []model {
	sum := sha256.Sum256([]byte(content))
	return []model{
		{
			Name: modelBlinkCode, Repo: "org/blink", Revision: "rev1", License: "MIT",
			Files: []modelFile{{Name: "model.bin", Remote: "remote.bin", Size: int64(len(content)), SHA256: hex.EncodeToString(sum[:])}},
		},
	}
}

// countingServer sirve body en cualquier ruta y cuenta las peticiones.
func countingServer(t *testing.T, body string) (modelDownloader, *atomic.Int32) {
	t.Helper()
	var requests atomic.Int32
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		requests.Add(1)
		if r.URL.Path != "/org/blink/resolve/rev1/remote.bin" {
			http.NotFound(w, r)
			return
		}
		w.Write([]byte(body))
	}))
	t.Cleanup(server.Close)
	return modelDownloader{host: server.URL, client: server.Client()}, &requests
}

func TestLoadCatalog(t *testing.T) {
	catalog, err := loadCatalog()
	if err != nil {
		t.Fatal(err)
	}
	names := []string{modelBlinkCode, modelBlinkText}
	if len(catalog) != len(names) {
		t.Fatalf("catálogo con %d modelos, se esperaban %d", len(catalog), len(names))
	}
	for i, m := range catalog {
		if m.Name != names[i] || len(m.Revision) != 40 || len(m.Files) == 0 {
			t.Errorf("modelo %d incompleto: %+v", i, m)
		}
		for _, file := range m.Files {
			if len(file.SHA256) != 64 || file.Size <= 0 {
				t.Errorf("%s/%s sin sha256 o tamaño", m.Name, file.Name)
			}
		}
	}
}

func TestDownloadVerifiesAndWritesManifest(t *testing.T) {
	downloader, requests := countingServer(t, "contenido del modelo")
	home := t.TempDir()
	ui := &recordingUI{}

	if err := downloader.install(testCatalog("contenido del modelo"), home, ui); err != nil {
		t.Fatal(err)
	}

	dir := filepath.Join(home, "models", modelBlinkCode)
	data, err := os.ReadFile(filepath.Join(dir, "model.bin"))
	if err != nil || string(data) != "contenido del modelo" {
		t.Fatalf("archivo final incorrecto: %q, %v", data, err)
	}
	if _, err := os.Stat(filepath.Join(dir, "model.bin.part")); !os.IsNotExist(err) {
		t.Error("quedó un .part")
	}
	manifest, err := os.ReadFile(filepath.Join(dir, "manifest.json"))
	if err != nil || !strings.Contains(string(manifest), `"revision": "rev1"`) {
		t.Fatalf("manifest incorrecto: %s, %v", manifest, err)
	}
	if requests.Load() != 1 {
		t.Errorf("%d peticiones, se esperaba 1", requests.Load())
	}
}

func TestDownloadWithWrongSHA256LeavesNothing(t *testing.T) {
	downloader, _ := countingServer(t, "contenido alterado")
	home := t.TempDir()

	err := downloader.install(testCatalog("contenido del modelo"), home, &recordingUI{})
	if err == nil || !strings.Contains(err.Error(), "sha256 incorrecto") {
		t.Fatalf("error = %v, se esperaba sha256 incorrecto", err)
	}
	entries, readErr := os.ReadDir(filepath.Join(home, "models", modelBlinkCode))
	if readErr != nil {
		t.Fatal(readErr)
	}
	for _, entry := range entries {
		t.Errorf("quedó %s", entry.Name())
	}
}

func TestDownloadReusesVerifiedFiles(t *testing.T) {
	downloader, requests := countingServer(t, "contenido del modelo")
	home := t.TempDir()
	catalog := testCatalog("contenido del modelo")
	if err := downloader.install(catalog, home, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	before := requests.Load()

	ui := &answerUI{answer: true}
	if err := downloader.install(catalog, home, ui); err != nil {
		t.Fatal(err)
	}
	if requests.Load() != before {
		t.Errorf("la reinstalación hizo %d peticiones", requests.Load()-before)
	}
	if len(ui.questions) != 0 {
		t.Errorf("preguntó sin necesidad: %v", ui.questions)
	}
}

func TestDownloadRepairsCorruptFile(t *testing.T) {
	downloader, requests := countingServer(t, "contenido del modelo")
	home := t.TempDir()
	dir := filepath.Join(home, "models", modelBlinkCode)
	if err := os.MkdirAll(dir, 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(dir, "model.bin"), []byte("xxxxxxxxxxxxxxxxxxxx"), 0o644); err != nil {
		t.Fatal(err)
	}

	if err := downloader.install(testCatalog("contenido del modelo"), home, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	data, _ := os.ReadFile(filepath.Join(dir, "model.bin"))
	if string(data) != "contenido del modelo" || requests.Load() != 1 {
		t.Errorf("no se reparó: %q con %d peticiones", data, requests.Load())
	}
}

func TestDownloadDeclinedStopsBeforeRequests(t *testing.T) {
	downloader, requests := countingServer(t, "contenido del modelo")
	ui := &answerUI{answer: false}

	err := downloader.install(testCatalog("contenido del modelo"), t.TempDir(), ui)
	if err == nil {
		t.Fatal("se esperaba un error al rechazar la descarga")
	}
	if requests.Load() != 0 {
		t.Errorf("%d peticiones tras rechazar", requests.Load())
	}
}
