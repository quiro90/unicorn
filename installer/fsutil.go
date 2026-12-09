package main

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"io/fs"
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
func writeFile(path string, data []byte, perm os.FileMode) error {
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		return err
	}
	return writeAtomic(path, perm, func(file *os.File) error {
		_, err := file.Write(data)
		return err
	})
}

// writeJSON escribe v como JSON con sangría de dos espacios y salto de línea final: así se lee
// a mano y un diff muestra solo lo que cambió.
func writeJSON(path string, v any) error {
	data, err := json.MarshalIndent(v, "", "  ")
	if err != nil {
		return err
	}
	return writeFile(path, append(data, '\n'), 0o644)
}

// removeIfExists borra path; que ya no exista no es un error.
func removeIfExists(path string) error {
	err := os.Remove(path)
	if errors.Is(err, fs.ErrNotExist) {
		return nil
	}
	return err
}

// rewriteWithBackup reescribe path (un archivo de configuración de otro programa) con el
// resultado de edit: antes guarda el original en <path>.bak-unicorn y conserva sus permisos.
// Devuelve false si el archivo quedó igual.
func rewriteWithBackup(path string, lang language, edit func(current []byte) ([]byte, error)) (changed bool, err error) {
	current, err := os.ReadFile(path)
	exists := err == nil
	if err != nil && !errors.Is(err, fs.ErrNotExist) {
		return false, err
	}
	edited, err := edit(current)
	if err != nil {
		return false, err
	}
	if exists && bytes.Equal(edited, current) {
		return false, nil
	}
	perm := os.FileMode(0o644)
	if exists {
		info, err := os.Stat(path)
		if err != nil {
			return false, err
		}
		perm = info.Mode().Perm()
		if err := os.WriteFile(path+".bak-unicorn", current, perm); err != nil {
			return false, fmt.Errorf(lang.text("no se pudo crear el respaldo: %w", "could not create the backup: %w"), err)
		}
	}
	if err := writeFile(path, edited, perm); err != nil {
		return false, err
	}
	return true, nil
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
