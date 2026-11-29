package main

import (
	"fmt"
	"io"
	"io/fs"
	"os"
	"path/filepath"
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
