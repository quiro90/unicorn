package main

import (
	"fmt"
	"io"
	"io/fs"
	"os"
	"path/filepath"
	"runtime"
)

// installBinary copia el binario de unicorn a <home>/bin y devuelve su ruta.
func installBinary(home string, payload fs.FS) (string, error) {
	source, err := openPayloadBinary(payload)
	if err != nil {
		return "", err
	}
	defer source.Close()

	target := filepath.Join(binDir(home), binaryName())
	err = writeAtomic(target, 0o755, func(file *os.File) error {
		_, err := io.Copy(file, source)
		return err
	})
	if err != nil {
		return "", fmt.Errorf("no se pudo escribir %s: %w (si unicorn está en uso, cierra los clientes que usan unicorn y reintenta)", target, err)
	}
	return target, nil
}

// installerName es el nombre de la copia del instalador en <home>/bin.
func installerName() string {
	if runtime.GOOS == "windows" {
		return "unicorn-installer.exe"
	}
	return "unicorn-installer"
}

// copySelf deja una copia del instalador en <home>/bin para modificar o desinstalar después
// (no hace nada si ya se está ejecutando esa copia, o si no se sabe cuál es el ejecutable).
func copySelf(home, self string) (string, error) {
	target := filepath.Join(binDir(home), installerName())
	if self == "" || samePath(self, target, runtime.GOOS == "windows") {
		return target, nil
	}
	source, err := os.Open(self)
	if err != nil {
		return "", err
	}
	defer source.Close()
	err = writeAtomic(target, 0o755, func(file *os.File) error {
		_, err := io.Copy(file, source)
		return err
	})
	if err != nil {
		return "", fmt.Errorf("no se pudo copiar el instalador a %s: %w", target, err)
	}
	return target, nil
}
