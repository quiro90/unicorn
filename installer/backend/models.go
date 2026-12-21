package main

import (
	"crypto/sha256"
	_ "embed"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"io/fs"
	"net/http"
	"os"
	"path/filepath"
	"strings"
)

const (
	huggingFaceURL = "https://huggingface.co"

	// Los dos modelos Blink del motor semántico (neural.rs Model::dir_name): código y texto.
	modelBlinkCode = "blink-code-16m"
	modelBlinkText = "blink-multilingual-64m"

	bytesPerMB = 1 << 20
)

//go:embed models.json
var catalogJSON []byte

// model es un modelo del catálogo embebido: una carpeta de <home>/models con
// archivos de una revisión fija de Hugging Face.
type model struct {
	Name     string      `json:"name"`
	Repo     string      `json:"repo"`
	Revision string      `json:"revision"`
	License  string      `json:"license,omitempty"`
	Files    []modelFile `json:"files"`
}

// modelFile es un archivo del modelo. Remote es su nombre en el repositorio
// cuando difiere del nombre local (Name).
type modelFile struct {
	Name   string `json:"name"`
	Remote string `json:"remote,omitempty"`
	Size   int64  `json:"size"`
	SHA256 string `json:"sha256"`
}

// modelManifest es el manifest.json que se deja junto a cada modelo.
type modelManifest struct {
	Name     string                      `json:"name"`
	Repo     string                      `json:"repo"`
	Revision string                      `json:"revision"`
	License  string                      `json:"license,omitempty"`
	BaseURL  string                      `json:"base_url"`
	Files    map[string]manifestFileInfo `json:"files"`
}

type manifestFileInfo struct {
	Size   int64  `json:"size"`
	SHA256 string `json:"sha256"`
}

func loadCatalog() ([]model, error) {
	var catalog []model
	if err := json.Unmarshal(catalogJSON, &catalog); err != nil {
		return nil, fmt.Errorf("catálogo de modelos inválido: %w", err)
	}
	return catalog, nil
}

// bytes es lo que pesa el modelo según el catálogo.
func (m model) bytes() int64 {
	var total int64
	for _, file := range m.Files {
		total += file.Size
	}
	return total
}

func (m model) dir(home string) string { return filepath.Join(home, "models", m.Name) }

func (m model) baseURL(host string) string {
	return fmt.Sprintf("%s/%s/resolve/%s/", host, m.Repo, m.Revision)
}

func (f modelFile) remoteName() string {
	if f.Remote != "" {
		return f.Remote
	}
	return f.Name
}

// installModels descarga y verifica los modelos Blink en <home>/models (si ya está, no hace nada).
func installModels(home string, ui UI) error {
	catalog, err := loadCatalog()
	if err != nil {
		return err
	}
	downloader := modelDownloader{host: huggingFaceURL, client: http.DefaultClient}
	return downloader.install(catalog, home, ui)
}

// modelDownloader descarga desde host; los tests lo apuntan a un httptest.Server.
type modelDownloader struct {
	host   string
	client *http.Client
}

func (d modelDownloader) install(catalog []model, home string, ui UI) error {
	pending, err := pendingFiles(catalog, home)
	if err != nil {
		return err
	}
	d.announceDownload(pending, ui)
	for _, m := range catalog {
		if err := d.fetchModel(m, home, ui); err != nil {
			return err
		}
	}
	return nil
}

// pendingFiles devuelve los archivos que faltan o no coinciden con el catálogo.
func pendingFiles(models []model, home string) ([]modelFile, error) {
	var pending []modelFile
	for _, m := range models {
		for _, file := range m.Files {
			ok, err := fileMatches(filepath.Join(m.dir(home), file.Name), file)
			if err != nil {
				return nil, err
			}
			if !ok {
				pending = append(pending, file)
			}
		}
	}
	return pending, nil
}

// announceDownload dice cuánto se va a descargar; la ventana ya lo mostró antes de confirmar.
func (d modelDownloader) announceDownload(pending []modelFile, ui UI) {
	if len(pending) == 0 {
		return
	}
	var total int64
	for _, file := range pending {
		total += file.Size
	}
	_, site, _ := strings.Cut(d.host, "://")
	text := ui.Lang().text
	ui.Info(fmt.Sprintf(text("Descargando %d MB de %s", "Downloading %d MB from %s"), total/bytesPerMB, site))
}

// fetchModel deja el modelo completo y verificado, con su manifest.json.
func (d modelDownloader) fetchModel(m model, home string, ui UI) error {
	dir := m.dir(home)
	if err := os.MkdirAll(dir, 0o755); err != nil {
		return err
	}
	text := ui.Lang().text
	for _, file := range m.Files {
		target := filepath.Join(dir, file.Name)
		ok, err := fileMatches(target, file)
		if err != nil {
			return err
		}
		if ok {
			ui.Info(fmt.Sprintf(text("%s/%s ya está descargado y verificado.", "%s/%s is already downloaded and verified."), m.Name, file.Name))
			continue
		}
		url := m.baseURL(d.host) + file.remoteName()
		if err := fetchVerified(d.client, url, target, file, m.Name+"/"+file.Name, ui); err != nil {
			return err
		}
	}
	return writeManifest(m, d.host, dir)
}

// fetchVerified descarga url a <destino>.part calculando el sha256 en streaming y solo
// renombra al nombre final si coincide con file; si no, borra el .part.
func fetchVerified(client *http.Client, url, target string, file modelFile, label string, ui UI) (err error) {
	text := ui.Lang().text
	response, err := client.Get(url)
	if err != nil {
		return fmt.Errorf(text("no se pudo descargar %s: %w", "could not download %s: %w"), url, err)
	}
	defer response.Body.Close()
	if response.StatusCode != http.StatusOK {
		return fmt.Errorf(text("no se pudo descargar %s: %s", "could not download %s: %s"), url, response.Status)
	}

	part := target + ".part"
	out, err := os.Create(part)
	if err != nil {
		return err
	}
	defer func() {
		out.Close()
		if err != nil {
			os.Remove(part)
		}
	}()

	hash := sha256.New()
	body := &progressReader{reader: io.LimitReader(response.Body, file.Size+1), ui: ui, label: label, total: file.Size}
	if _, err = io.Copy(io.MultiWriter(out, hash), body); err != nil {
		return fmt.Errorf(text("descarga interrumpida de %s: %w", "download of %s interrupted: %w"), url, err)
	}
	// el tamaño primero: una respuesta corta o larga da un error más claro que el sha256
	if body.done != file.Size {
		return fmt.Errorf(text("tamaño incorrecto de %s", "incorrect size for %s"), label)
	}
	if got := hex.EncodeToString(hash.Sum(nil)); got != file.SHA256 {
		return fmt.Errorf(text("sha256 incorrecto en %s: esperado %s, recibido %s", "wrong sha256 in %s: expected %s, got %s"), label, file.SHA256, got)
	}
	if err = out.Close(); err != nil {
		return err
	}
	return os.Rename(part, target)
}

// progressReader informa el avance a la UI cada vez que cambia el porcentaje.
type progressReader struct {
	reader  io.Reader
	ui      UI
	label   string
	total   int64
	done    int64
	percent int64
}

func (p *progressReader) Read(buf []byte) (int, error) {
	n, err := p.reader.Read(buf)
	p.done += int64(n)
	if percent := min(100, p.done*100/max(p.total, 1)); percent != p.percent {
		p.percent = percent
		p.ui.Progress(p.label, p.done, p.total)
	}
	return n, err
}

// fileMatches indica si path existe con el tamaño y el sha256 del catálogo.
func fileMatches(path string, file modelFile) (bool, error) {
	info, err := os.Stat(path)
	if errors.Is(err, fs.ErrNotExist) {
		return false, nil
	}
	if err != nil {
		return false, err
	}
	if info.IsDir() || info.Size() != file.Size {
		return false, nil
	}
	sum, err := fileSHA256(path)
	if err != nil {
		return false, err
	}
	return sum == file.SHA256, nil
}

func fileSHA256(path string) (string, error) {
	in, err := os.Open(path)
	if err != nil {
		return "", err
	}
	defer in.Close()
	hash := sha256.New()
	if _, err := io.Copy(hash, in); err != nil {
		return "", err
	}
	return hex.EncodeToString(hash.Sum(nil)), nil
}

func writeManifest(m model, host, dir string) error {
	manifest := modelManifest{
		Name:     m.Name,
		Repo:     m.Repo,
		Revision: m.Revision,
		License:  m.License,
		BaseURL:  m.baseURL(host),
		Files:    make(map[string]manifestFileInfo, len(m.Files)),
	}
	for _, file := range m.Files {
		manifest.Files[file.Name] = manifestFileInfo{Size: file.Size, SHA256: file.SHA256}
	}
	return writeJSON(filepath.Join(dir, "manifest.json"), manifest)
}
