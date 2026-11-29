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

// removalUI acepta la descarga y responde con answer solo la pregunta de borrado.
type removalUI struct{ answerUI }

func (ui *removalUI) Confirm(question string, def bool) (bool, error) {
	if strings.HasPrefix(question, "Se descargarán") {
		return true, nil
	}
	return ui.answerUI.Confirm(question, def)
}

func testCatalog(content string) []model {
	sum := sha256.Sum256([]byte(content))
	return []model{
		{
			Name: modelPotion, Repo: "org/potion", Revision: "rev1", License: "MIT",
			Files: []modelFile{{Name: "model.bin", Remote: "remote.bin", Size: int64(len(content)), SHA256: hex.EncodeToString(sum[:])}},
		},
		{
			Name: modelQwenEmbed, Repo: "org/qwen", Revision: "rev2",
			Files: []modelFile{{Name: "model.gguf", Size: 1, SHA256: strings.Repeat("0", 64)}},
		},
	}
}

// countingServer sirve body en cualquier ruta y cuenta las peticiones.
func countingServer(t *testing.T, body string) (modelDownloader, *atomic.Int32) {
	t.Helper()
	var requests atomic.Int32
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		requests.Add(1)
		if r.URL.Path != "/org/potion/resolve/rev1/remote.bin" {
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
	names := []string{modelPotion, modelQwenEmbed, modelQwenRerank}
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

func TestModelNames(t *testing.T) {
	cases := []struct {
		plan Plan
		want string
	}{
		{Plan{Engine: engineNone}, ""},
		{Plan{Engine: enginePotion}, modelPotion},
		{Plan{Engine: engineQwen}, modelQwenEmbed},
		{Plan{Engine: engineQwen, Rerank: true}, modelQwenEmbed + "," + modelQwenRerank},
	}
	for _, c := range cases {
		if got := strings.Join(modelNames(c.plan), ","); got != c.want {
			t.Errorf("%+v: %q, se esperaba %q", c.plan, got, c.want)
		}
	}
}

func TestDownloadVerifiesAndWritesManifest(t *testing.T) {
	downloader, requests := countingServer(t, "contenido del modelo")
	home := t.TempDir()
	ui := &recordingUI{}

	if err := downloader.install(testCatalog("contenido del modelo"), Plan{Engine: enginePotion}, home, ui); err != nil {
		t.Fatal(err)
	}

	dir := filepath.Join(home, "models", modelPotion)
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

	err := downloader.install(testCatalog("contenido del modelo"), Plan{Engine: enginePotion}, home, &recordingUI{})
	if err == nil || !strings.Contains(err.Error(), "sha256 incorrecto") {
		t.Fatalf("error = %v, se esperaba sha256 incorrecto", err)
	}
	entries, readErr := os.ReadDir(filepath.Join(home, "models", modelPotion))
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
	plan := Plan{Engine: enginePotion}
	if err := downloader.install(catalog, plan, home, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	before := requests.Load()

	ui := &answerUI{answer: true}
	if err := downloader.install(catalog, plan, home, ui); err != nil {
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
	dir := filepath.Join(home, "models", modelPotion)
	if err := os.MkdirAll(dir, 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(dir, "model.bin"), []byte("xxxxxxxxxxxxxxxxxxxx"), 0o644); err != nil {
		t.Fatal(err)
	}

	if err := downloader.install(testCatalog("contenido del modelo"), Plan{Engine: enginePotion}, home, &recordingUI{}); err != nil {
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

	err := downloader.install(testCatalog("contenido del modelo"), Plan{Engine: enginePotion}, t.TempDir(), ui)
	if err == nil {
		t.Fatal("se esperaba un error al rechazar la descarga")
	}
	if requests.Load() != 0 {
		t.Errorf("%d peticiones tras rechazar", requests.Load())
	}
}

func TestEngineNoneMakesNoRequests(t *testing.T) {
	downloader, requests := countingServer(t, "contenido del modelo")
	home := t.TempDir()

	if err := downloader.install(testCatalog("contenido del modelo"), Plan{Engine: engineNone}, home, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	if requests.Load() != 0 {
		t.Errorf("%d peticiones con motor none", requests.Load())
	}
	if _, err := os.Stat(filepath.Join(home, "models")); !os.IsNotExist(err) {
		t.Error("se creó la carpeta models con motor none")
	}
}

func TestSwitchingEngineOffersToRemoveOldModel(t *testing.T) {
	for _, accept := range []bool{false, true} {
		home := t.TempDir()
		old := filepath.Join(home, "models", modelQwenEmbed)
		if err := os.MkdirAll(old, 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(filepath.Join(old, "model.gguf"), []byte("viejo"), 0o644); err != nil {
			t.Fatal(err)
		}
		downloader, _ := countingServer(t, "contenido del modelo")
		ui := &removalUI{answerUI: answerUI{answer: accept}}

		if err := downloader.install(testCatalog("contenido del modelo"), Plan{Engine: enginePotion}, home, ui); err != nil {
			t.Fatal(err)
		}
		_, err := os.Stat(old)
		if removed := os.IsNotExist(err); removed != accept {
			t.Errorf("respuesta %v: modelo borrado = %v", accept, removed)
		}
		if !strings.Contains(ui.questions[len(ui.questions)-1], modelQwenEmbed) {
			t.Errorf("la pregunta no nombra el modelo: %v", ui.questions)
		}
	}
}
