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

// hasShortcut dice si existen los dos accesos directos (en macOS son carpetas .app).
func hasShortcut(env environment) bool {
	for _, file := range []string{shortcutFile(env), desktopShortcutFile(env)} {
		if _, err := os.Stat(file); err != nil {
			return false
		}
	}
	return true
}

// createShortcut crea el acceso directo a la copia del manager en el menú del sistema y en el
// Escritorio, y anota los dos en el registro (la desinstalación los borra).
func createShortcut(env environment, manager string, ui UI) error {
	for _, file := range []string{shortcutFile(env), desktopShortcutFile(env)} {
		if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
			return err
		}
		if err := writeShortcut(file, manager, env); err != nil {
			return fmt.Errorf(ui.Lang().text("no se pudo crear el acceso directo %s: %w", "could not create the shortcut %s: %w"), file, err)
		}
		ui.Info(fmt.Sprintf(ui.Lang().text("Acceso directo creado en %s", "Shortcut created at %s"), file))
		if err := recordInstallation(env, "", kindShortcut, file); err != nil {
			return err
		}
	}
	return nil
}

// xdgDesktopDir lee XDG_DESKTOP_DIR de user-dirs.dirs (formato de xdg-user-dirs: una línea
// `XDG_DESKTOP_DIR="$HOME/Escritorio"`); sin el archivo o sin la línea, ~/Desktop. Vive acá y
// no en shortcut_linux.go para poder probarla en cualquier sistema.
func xdgDesktopDir(userHome string, getenv func(string) string) string {
	config := getenv("XDG_CONFIG_HOME")
	if config == "" {
		config = filepath.Join(userHome, ".config")
	}
	fallback := filepath.Join(userHome, "Desktop")
	file, err := os.Open(filepath.Join(config, "user-dirs.dirs"))
	if err != nil {
		return fallback
	}
	defer file.Close()
	lines := bufio.NewScanner(file)
	for lines.Scan() {
		value, ok := strings.CutPrefix(strings.TrimSpace(lines.Text()), "XDG_DESKTOP_DIR=")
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
