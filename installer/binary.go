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

// launchDetached abre un ejecutable sin esperarlo ni atarlo a este proceso.
func launchDetached(path string) error {
	cmd := exec.Command(path)
	cmd.Dir = filepath.Dir(path)
	if err := cmd.Start(); err != nil {
		return err
	}
	return cmd.Process.Release()
}

// installBinary copia el binario de unicorn a <home>/bin y devuelve su ruta.
func installBinary(home string, payload fs.FS, lang language) (string, error) {
	source, err := openPayloadBinary(payload, lang)
	if err != nil {
		return "", err
	}
	defer source.Close()

	target := unicornBin(home)
	err = writeAtomic(target, 0o755, func(file *os.File) error {
		_, err := io.Copy(file, source)
		return err
	})
	if err != nil {
		return "", fmt.Errorf(lang.text("no se pudo escribir %s: %w (si unicorn está en uso, cierra los clientes que usan unicorn y reintenta)",
			"could not write %s: %w (if unicorn is in use, close the clients that use it and retry)"), target, err)
	}
	return target, nil
}

// stopEngine le pide al binario instalado que cierre su daemon de embeddings: en Windows un
// binario en uso no se puede pisar, y un daemon viejo seguiría sirviendo la versión anterior.
// Sin binario o sin daemon no hace nada; un error se ignora (lo peor es el aviso de
// installBinary).
func stopEngine(home string) {
	bin := unicornBin(home)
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

// unicornBin es el binario de unicorn instalado en <home>/bin.
func unicornBin(home string) string { return filepath.Join(binDir(home), binaryName()) }

// managerName es el nombre de la copia del manager en <home>/bin.
func managerName() string {
	if runtime.GOOS == "windows" {
		return "unicorn-manager.exe"
	}
	return "unicorn-manager"
}

// copySelf deja una copia del manager en <home>/bin para modificar o desinstalar después
// (no hace nada si ya se está ejecutando esa copia, o si no se sabe cuál es el ejecutable).
func copySelf(home, self string, lang language) (string, error) {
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
		return "", fmt.Errorf(lang.text("no se pudo copiar el manager a %s (si el Unicorn Manager instalado está abierto, cerralo y probá de nuevo): %w",
			"could not copy the manager to %s (if the installed Unicorn Manager is open, close it and try again): %w"), target, err)
	}
	return target, nil
}
