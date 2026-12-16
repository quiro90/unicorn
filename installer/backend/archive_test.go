package main

import (
	"os"
	"path/filepath"
	"testing"
)

func TestExtractRejectsPathsOutsideTheFolder(t *testing.T) {
	dir := t.TempDir()
	archive := filepath.Join(dir, "bad.zip")
	if err := os.WriteFile(archive, zipOf(t, map[string]string{"../evil.txt": "x"}), 0o644); err != nil {
		t.Fatal(err)
	}
	if err := extract(archive, filepath.Join(dir, "out")); err == nil {
		t.Fatal("una ruta con .. debería rechazarse")
	}
	if fileExists(filepath.Join(dir, "evil.txt")) {
		t.Fatal("se escribió fuera de la carpeta")
	}
}
