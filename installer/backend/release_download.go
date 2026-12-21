package main

import (
	"archive/tar"
	"archive/zip"
	"compress/gzip"
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"io"
	"net/http"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"time"
)

// DownloadRelease deja verificado el Manager de la versión ofrecida. La ventana pasa a
// «preparando» cuando el avance llega al total: falta comprobar y extraer.
func (s *ManagerService) DownloadRelease() error {
	lang := initialLanguage(s.env)
	unlock, err := s.exclusive(lang)
	if err != nil {
		return err
	}
	defer unlock()
	if s.CheckRelease() == "" || !installationComplete(s.env) {
		return errors.New(lang.text("actualización no disponible", "update unavailable"))
	}
	if s.updates.prepared != "" {
		return nil
	}
	downloads, err := s.updates.downloads(s.env)
	if err != nil {
		return err
	}
	ui := &eventUI{lang: lang, emit: s.emit, progress: eventReleaseProgress}
	s.updates.prepared, s.updates.hash, err = prepareRelease(s.updates.selected, downloads, managerName(), ui)
	return err
}

func prepareRelease(offer releaseOffer, downloads, name string, ui UI) (path, sum string, err error) {
	if !filepath.IsAbs(downloads) {
		return "", "", errors.New(ui.Lang().text("carpeta de descargas no disponible", "Downloads folder unavailable"))
	}
	if err = os.MkdirAll(downloads, 0700); err != nil {
		return "", "", err
	}
	dir, err := os.MkdirTemp(downloads, "unicorn-"+offer.tag+"-")
	if err != nil {
		return "", "", err
	}
	defer func() {
		if err != nil {
			os.RemoveAll(dir)
		}
	}()
	archive := filepath.Join(dir, offer.asset.Name)
	file := modelFile{Size: offer.asset.Size, SHA256: strings.TrimPrefix(offer.asset.Digest, "sha256:")}
	if err = fetchVerified(&http.Client{Timeout: 10 * time.Minute}, offer.url, archive, file, offer.tag, ui); err != nil {
		return "", "", err
	}
	path = filepath.Join(dir, name)
	out, err := os.OpenFile(path, os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0700)
	if err != nil {
		return "", "", err
	}
	hash := sha256.New()
	err = extractRelease(archive, name, io.MultiWriter(out, hash), ui.Lang())
	closeErr := out.Close()
	if err != nil {
		return "", "", err
	}
	if closeErr != nil {
		return "", "", closeErr
	}
	return path, hex.EncodeToString(hash.Sum(nil)), nil
}

// extractRelease copia a out la única entrada name del paquete. No usa extract (archive.go):
// ese carga el tar entero en memoria y escribe todas las entradas.
func extractRelease(path, name string, out io.Writer, lang language) error {
	invalid := errors.New(lang.text("ejecutable ausente o inválido en el paquete", "missing or invalid executable in package"))
	entry := &releaseEntry{name: name, out: out, invalid: invalid}
	var err error
	if strings.HasSuffix(path, ".zip") {
		err = extractZipEntry(path, entry)
	} else {
		err = extractTarEntry(path, entry)
	}
	if err != nil {
		return err
	}
	if !entry.found {
		return invalid
	}
	return nil
}

// releaseEntry rechaza rutas inseguras en todo el paquete, y un ejecutable repetido, vacío o
// que no sea un archivo común.
type releaseEntry struct {
	name    string
	out     io.Writer
	invalid error
	found   bool
}

// wanted dice si la entrada es el ejecutable buscado; un error corta la extracción.
func (e *releaseEntry) wanted(name string, regular bool) (bool, error) {
	if unsafeName(name) {
		return false, e.invalid
	}
	if name != e.name {
		return false, nil
	}
	if !regular || e.found {
		return false, e.invalid
	}
	return true, nil
}

func (e *releaseEntry) copy(reader io.Reader) error {
	e.found = true
	n, err := io.Copy(e.out, reader)
	if err == nil && n == 0 {
		return e.invalid
	}
	return err
}

func extractZipEntry(path string, entry *releaseEntry) error {
	z, err := zip.OpenReader(path)
	if err != nil {
		return err
	}
	defer z.Close()
	for _, f := range z.File {
		wanted, err := entry.wanted(f.Name, f.Mode().IsRegular())
		if err != nil {
			return err
		}
		if !wanted {
			continue
		}
		reader, err := f.Open()
		if err != nil {
			return err
		}
		err = entry.copy(reader)
		reader.Close()
		if err != nil {
			return err
		}
	}
	return nil
}

func extractTarEntry(path string, entry *releaseEntry) error {
	f, err := os.Open(path)
	if err != nil {
		return err
	}
	defer f.Close()
	g, err := gzip.NewReader(f)
	if err != nil {
		return err
	}
	defer g.Close()
	tr := tar.NewReader(g)
	for {
		h, err := tr.Next()
		if errors.Is(err, io.EOF) {
			return nil
		}
		if err != nil {
			return err
		}
		wanted, err := entry.wanted(h.Name, h.Typeflag == tar.TypeReg)
		if err != nil {
			return err
		}
		if wanted {
			if err := entry.copy(tr); err != nil {
				return err
			}
		}
	}
}

// Un archivo borrado o cambiado requiere una descarga nueva. Un fallo del sistema al
// abrirlo permite reintentar con la misma copia ya verificada.
func (s *ManagerService) OpenRelease() (bool, error) {
	unlock, err := s.exclusive(initialLanguage(s.env))
	if err != nil {
		return false, err
	}
	defer unlock()
	u := &s.updates
	if u.launched {
		return true, nil
	}
	if u.prepared == "" || !installationComplete(s.env) {
		return false, nil
	}
	info, err := os.Lstat(u.prepared)
	if err == nil && info.Mode().IsRegular() {
		sum, err := fileSHA256(u.prepared)
		if err == nil && sum == u.hash {
			if err := s.env.launch(u.prepared); err != nil {
				return false, err
			}
			u.launched = true
			return true, nil
		}
	}
	u.prepared = ""
	u.hash = ""
	return false, nil
}

// unsafeName: una ruta absoluta o con «..» escribiría fuera de la carpeta.
func unsafeName(name string) bool {
	if strings.HasPrefix(name, "/") || filepath.IsAbs(name) {
		return true
	}
	return slices.Contains(strings.Split(strings.ReplaceAll(name, `\`, "/"), "/"), "..")
}
