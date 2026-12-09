package main

import (
	"archive/tar"
	"archive/zip"
	"bytes"
	"compress/gzip"
	"errors"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"slices"
	"strings"
)

// Extracción de comprimidos (.zip y .tar.gz) sin dependencias externas: la usa la descarga de
// llama.cpp. Rechaza rutas que salen de la carpeta destino y enlaces absolutos.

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
