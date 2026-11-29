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
	"slices"
	"strings"
)

const (
	huggingFaceURL = "https://huggingface.co"

	modelPotion     = "potion-code-16m-v2"
	modelQwenEmbed  = "qwen3-embedding-0.6b-q8_0"
	modelQwenRerank = "qwen3-reranker-0.6b-q8_0"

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

// modelNames son las carpetas que el plan necesita.
func modelNames(plan Plan) []string {
	switch plan.Engine {
	case enginePotion:
		return []string{modelPotion}
	case engineQwen:
		if plan.Rerank {
			return []string{modelQwenEmbed, modelQwenRerank}
		}
		return []string{modelQwenEmbed}
	}
	return nil
}

// installModels descarga y verifica los modelos del motor elegido en
// <home>/models; no hace nada si plan.Engine es engineNone.
func installModels(plan Plan, home string, ui UI) error {
	catalog, err := loadCatalog()
	if err != nil {
		return err
	}
	downloader := modelDownloader{host: huggingFaceURL, client: http.DefaultClient}
	return downloader.install(catalog, plan, home, ui)
}

// modelDownloader descarga desde host; los tests lo apuntan a un httptest.Server.
type modelDownloader struct {
	host   string
	client *http.Client
}

func (d modelDownloader) install(catalog []model, plan Plan, home string, ui UI) error {
	wanted, unused := splitCatalog(catalog, modelNames(plan))
	pending, err := pendingFiles(wanted, home)
	if err != nil {
		return err
	}
	if err := d.confirmDownload(pending, ui); err != nil {
		return err
	}
	for _, m := range wanted {
		if err := d.fetchModel(m, home, ui); err != nil {
			return err
		}
	}
	return offerRemoval(unused, home, ui)
}

// splitCatalog separa los modelos pedidos de los demás.
func splitCatalog(catalog []model, names []string) (wanted, unused []model) {
	for _, m := range catalog {
		if slices.Contains(names, m.Name) {
			wanted = append(wanted, m)
		} else {
			unused = append(unused, m)
		}
	}
	return wanted, unused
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

func (d modelDownloader) confirmDownload(pending []modelFile, ui UI) error {
	if len(pending) == 0 {
		return nil
	}
	var total int64
	for _, file := range pending {
		total += file.Size
	}
	_, site, _ := strings.Cut(d.host, "://")
	text := ui.Lang().text
	question := fmt.Sprintf(text("Se descargarán %d MB de %s. ¿Continuar?", "%d MB will be downloaded from %s. Continue?"), total/bytesPerMB, site)
	ok, err := ui.Confirm(question, true)
	if err != nil {
		return err
	}
	if !ok {
		return errors.New("descarga de modelos cancelada")
	}
	return nil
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
		if err := d.download(m, file, target, ui); err != nil {
			return err
		}
	}
	return writeManifest(m, d.host, dir)
}

// download escribe a <destino>.part calculando el sha256 en streaming y solo
// renombra al nombre final si coincide; si no, borra el .part.
func (d modelDownloader) download(m model, file modelFile, target string, ui UI) (err error) {
	url := m.baseURL(d.host) + file.remoteName()
	response, err := d.client.Get(url)
	if err != nil {
		return fmt.Errorf("no se pudo descargar %s: %w", url, err)
	}
	defer response.Body.Close()
	if response.StatusCode != http.StatusOK {
		return fmt.Errorf("no se pudo descargar %s: %s", url, response.Status)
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
	label := m.Name + "/" + file.Name
	body := &progressReader{reader: response.Body, ui: ui, label: label, total: file.Size}
	if _, err = io.Copy(io.MultiWriter(out, hash), body); err != nil {
		return fmt.Errorf("descarga interrumpida de %s: %w", url, err)
	}
	if got := hex.EncodeToString(hash.Sum(nil)); got != file.SHA256 {
		return fmt.Errorf("sha256 incorrecto en %s: esperado %s, recibido %s", label, file.SHA256, got)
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
	data, err := json.MarshalIndent(manifest, "", "  ")
	if err != nil {
		return err
	}
	return writeAtomic(filepath.Join(dir, "manifest.json"), 0o644, func(file *os.File) error {
		_, err := file.Write(append(data, '\n'))
		return err
	})
}

// offerRemoval ofrece borrar los modelos del catálogo que están en disco y el
// plan ya no usa (por ejemplo, tras cambiar de motor). Con --yes se conservan.
func offerRemoval(unused []model, home string, ui UI) error {
	text := ui.Lang().text
	for _, m := range unused {
		dir := m.dir(home)
		size, err := dirSize(dir)
		if errors.Is(err, fs.ErrNotExist) {
			continue
		}
		if err != nil {
			return err
		}
		question := fmt.Sprintf(text("¿Borrar el modelo %s (%d MB) que ya no se usa?", "Delete the model %s (%d MB) that is no longer used?"), m.Name, size/bytesPerMB)
		remove, err := ui.Confirm(question, false)
		if err != nil {
			return err
		}
		if !remove {
			continue
		}
		if err := os.RemoveAll(dir); err != nil {
			return err
		}
		ui.Info(fmt.Sprintf(text("Modelo %s borrado.", "Model %s deleted."), m.Name))
	}
	return nil
}

func dirSize(dir string) (int64, error) {
	var total int64
	err := filepath.WalkDir(dir, func(_ string, entry fs.DirEntry, err error) error {
		if err != nil || entry.IsDir() {
			return err
		}
		info, err := entry.Info()
		if err != nil {
			return err
		}
		total += info.Size()
		return nil
	})
	return total, err
}
