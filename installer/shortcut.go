package main

import (
	"bufio"
	"errors"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"strings"
)

// shortcutTitle es el nombre visible del acceso directo en el menú del sistema.
const shortcutTitle = "Unicorn Manager"

// logoFileName es el logo dentro del payload; el script de compilación lo copia de
// assets/unicorn.logo.png. El .desktop de Linux lo necesita como archivo.
const logoFileName = "unicorn.png"

// shortcutFile es el acceso directo en el menú del sistema; desktopShortcutFile, en el Escritorio.
func shortcutFile(env environment) string { return filepath.Join(env.shortcutDir, shortcutFileName()) }

func desktopShortcutFile(env environment) string {
	return filepath.Join(env.desktopDir, shortcutFileName())
}

// Shortcuts son los accesos directos al Manager instalado: en el menú del sistema y en el
// Escritorio.
type Shortcuts struct {
	Menu    bool `json:"menu"`
	Desktop bool `json:"desktop"`
}

// applyShortcuts crea los accesos elegidos (anotados en el registro: la desinstalación los
// borra), quita los no elegidos que hubiera y guarda la elección para reaplicar y actualizar.
func applyShortcuts(env environment, manager string, chosen Shortcuts, ui UI) error {
	text := ui.Lang().text
	places := []struct {
		file   string
		wanted bool
	}{{shortcutFile(env), chosen.Menu}, {desktopShortcutFile(env), chosen.Desktop}}
	for _, place := range places {
		file := place.file
		if !place.wanted {
			if err := removeShortcutFile(file, ui.Lang()); err != nil {
				return err
			}
			continue
		}
		if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
			return err
		}
		if err := writeShortcut(file, manager, env); err != nil {
			return fmt.Errorf(text("no se pudo crear el acceso directo %s: %w", "could not create the shortcut %s: %w"), file, err)
		}
		ui.Info(fmt.Sprintf(text("Acceso directo creado en %s", "Shortcut created at %s"), file))
		if err := recordInstallation(env, "", kindShortcut, file); err != nil {
			return err
		}
	}
	return saveShortcutChoice(env, chosen)
}

// xdgDesktopDir lee XDG_DESKTOP_DIR de user-dirs.dirs (formato de xdg-user-dirs: una línea
// `XDG_DESKTOP_DIR="$HOME/Escritorio"`); sin el archivo o sin la línea, ~/Desktop. Vive acá y
// no en shortcut_linux.go para poder probarla en cualquier sistema.
func xdgDesktopDir(userHome string, getenv func(string) string) string {
	return xdgUserDir(userHome, getenv, "XDG_DESKTOP_DIR", "Desktop")
}

func xdgUserDir(userHome string, getenv func(string) string, key, base string) string {
	config := getenv("XDG_CONFIG_HOME")
	if config == "" {
		config = filepath.Join(userHome, ".config")
	}
	fallback := filepath.Join(userHome, base)
	file, err := os.Open(filepath.Join(config, "user-dirs.dirs"))
	if err != nil {
		return fallback
	}
	defer file.Close()
	lines := bufio.NewScanner(file)
	for lines.Scan() {
		value, ok := strings.CutPrefix(strings.TrimSpace(lines.Text()), key+"=")
		if !ok {
			continue
		}
		value = strings.Trim(value, `"`)
		if rest, ok := strings.CutPrefix(value, "$HOME"); ok {
			return filepath.Join(userHome, filepath.FromSlash(rest))
		}
		if filepath.IsAbs(value) {
			return value
		}
	}
	return fallback
}

// removeShortcutFile borra el acceso directo; que ya no esté no es un error.
func removeShortcutFile(file string, lang language) error {
	if err := os.RemoveAll(file); err != nil && !errors.Is(err, fs.ErrNotExist) {
		return fmt.Errorf(lang.text("no se pudo quitar el acceso directo %s: %w", "could not remove the shortcut %s: %w"), file, err)
	}
	return nil
}
