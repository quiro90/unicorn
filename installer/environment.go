package main

import (
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"runtime"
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
	// shortcutDir es la carpeta del menú del sistema y desktopDir el Escritorio: el acceso
	// directo va a las dos.
	shortcutDir string
	desktopDir  string
	// launch abre otro ejecutable desprendido (el Manager instalado, después de actualizar).
	launch func(path string) error
	// startCleanup lanza el Manager dado en segundo plano para borrar los ejecutables apartados
	// que siguen en uso; en los tests se reemplaza.
	startCleanup func(manager string) error
	// version es lo que responde `unicorn --version` del binario dado; en los tests se reemplaza.
	version func(bin string) string
	// cli corre el binario `unicorn` (cualquier subcomando); en los tests se reemplaza.
	cli cliRunner
	// llama es lo que se mira del equipo para `llama-server`; schedule, la tarea programada de
	// la memoria de sesiones. Los tests los reemplazan.
	llama    llamaSystem
	schedule scheduler
	// agentCLI corre la CLI de un agente (`openclaw plugins enable …`); en los tests se reemplaza.
	agentCLI func(name string, args ...string) error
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
		shortcutDir: defaultShortcutDir(userHome, os.Getenv), desktopDir: defaultDesktopDir(userHome, os.Getenv),
		launch: launchDetached, startCleanup: startCleanup, version: unicornVersion,
		cli: defaultCLIRunner(), llama: defaultLlamaSystem(os.Getenv), agentCLI: runAgentCLI,
		schedule: scheduler{goos: runtime.GOOS, home: home, userHome: userHome, uid: os.Getuid(),
			system: defaultSystem}}, nil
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
