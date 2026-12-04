package main

import (
	"context"
	"fmt"
	"io"
	"io/fs"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"time"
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

// stopEngine le pide al binario instalado que cierre su daemon de embeddings: en Windows un
// binario en uso no se puede pisar, y un daemon viejo seguiría sirviendo la versión anterior.
// Sin binario o sin daemon no hace nada; un error se ignora (lo peor es el aviso de
// installBinary).
func stopEngine(home string) {
	bin := filepath.Join(binDir(home), binaryName())
	if _, err := os.Stat(bin); err != nil {
		return
	}
	ctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()
	cmd := exec.CommandContext(ctx, bin, "engine", "--stop")
	hideWindow(cmd)
	_ = cmd.Run()
	// el daemon termina de salir y suelta el ejecutable
	time.Sleep(300 * time.Millisecond)
}

// managerName es el nombre de la copia del manager en <home>/bin.
func managerName() string {
	if runtime.GOOS == "windows" {
		return "unicorn-manager.exe"
	}
	return "unicorn-manager"
}

// copySelf deja una copia del manager en <home>/bin para modificar o desinstalar después
// (no hace nada si ya se está ejecutando esa copia, o si no se sabe cuál es el ejecutable).
func copySelf(home, self string) (string, error) {
	target := filepath.Join(binDir(home), managerName())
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
		return "", fmt.Errorf("no se pudo copiar el manager a %s: %w", target, err)
	}
	return target, nil
}
