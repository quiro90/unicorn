package main

import (
	"os"
	"path/filepath"
	"strings"
)

// writeAtomic escribe path a través de un archivo temporal en la misma carpeta
// y lo renombra al terminar, de modo que nunca queda un archivo a medias.
func writeAtomic(path string, perm os.FileMode, write func(*os.File) error) error {
	tmp, err := os.CreateTemp(filepath.Dir(path), ".unicorn-*.tmp")
	if err != nil {
		return err
	}
	defer os.Remove(tmp.Name()) // no hace nada si el rename tuvo éxito
	if err := write(tmp); err != nil {
		tmp.Close()
		return err
	}
	if err := tmp.Chmod(perm); err != nil {
		tmp.Close()
		return err
	}
	if err := tmp.Close(); err != nil {
		return err
	}
	return os.Rename(tmp.Name(), path)
}

// writeFile escribe data en path de forma atómica, creando la carpeta si falta.
func writeFile(path string, data []byte) error {
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		return err
	}
	return writeAtomic(path, 0o644, func(file *os.File) error {
		_, err := file.Write(data)
		return err
	})
}

func fileExists(path string) bool {
	info, err := os.Stat(path)
	return err == nil && !info.IsDir()
}

func dirExists(path string) bool {
	info, err := os.Stat(path)
	return err == nil && info.IsDir()
}

// insideDir dice si file está dentro de dir (en cualquier nivel).
func insideDir(file, dir string) bool {
	rel, err := filepath.Rel(dir, file)
	return err == nil && rel != "." && !strings.HasPrefix(rel, "..")
}
