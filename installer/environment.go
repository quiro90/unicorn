package main

import (
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
)

// environment reúne lo que el manager toma del sistema, para poder reemplazarlo en los tests.
type environment struct {
	home     string // ~/.unicorn, o UNICORN_HOME
	userHome string // home del usuario
	payload  fs.FS  // contiene unicorn[.exe] y la plantilla de la skill
	path     PathManager
	getenv   func(string) string // os.Getenv; los tests lo reemplazan
	// models descarga los modelos Blink; en los tests se reemplaza para no usar la red.
	models func(home string, ui UI) error
	// stopEngine cierra el daemon de embeddings de unicorn (`unicorn engine`) antes de pisar o
	// borrar el binario; en los tests se reemplaza.
	stopEngine func(home string)
	// self es el ejecutable del manager, que se copia a <home>/bin ("" en los tests).
	self string
	// shortcutDir es la carpeta del menú del sistema donde va el acceso directo.
	shortcutDir string
	// version es lo que responde `unicorn --version` del binario dado; en los tests se reemplaza.
	version func(bin string) string
	// memory habla con `unicorn memory …`; en los tests se reemplaza.
	memory memoryRunner
}

func defaultEnvironment() (environment, error) {
	userHome, err := os.UserHomeDir()
	if err != nil {
		return environment{}, fmt.Errorf("no se encontró el home del usuario: %w", err)
	}
	home := os.Getenv("UNICORN_HOME") // solo para tests
	if home == "" {
		home = filepath.Join(userHome, ".unicorn")
	}
	self, _ := os.Executable()
	return environment{home: home, userHome: userHome, payload: payloadRoot(), path: newPathManager(userHome),
		getenv: os.Getenv, models: installModels, stopEngine: stopEngine, self: self,
		shortcutDir: defaultShortcutDir(userHome, os.Getenv), version: unicornVersion,
		memory: defaultMemoryRunner()}, nil
}

// binDir es la carpeta del binario dentro de home.
func binDir(home string) string { return filepath.Join(home, "bin") }

// ensureLayout crea <home>/{bin,models,tmp}.
func ensureLayout(home string) error {
	for _, name := range []string{"bin", "models", "tmp"} {
		if err := os.MkdirAll(filepath.Join(home, name), 0o755); err != nil {
			return err
		}
	}
	return nil
}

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

func fileExists(path string) bool {
	info, err := os.Stat(path)
	return err == nil && !info.IsDir()
}
