package main

import (
	"errors"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
)

// shortcutTitle es el nombre visible del acceso directo en el menú del sistema.
const shortcutTitle = "Unicorn Manager"

// logoFileName es el logo dentro del payload; el script de compilación lo copia de
// assets/unicorn.logo.png. El .desktop de Linux lo necesita como archivo.
const logoFileName = "unicorn.png"

// shortcutFile es el acceso directo en la carpeta del menú del sistema (env.shortcutDir).
func shortcutFile(env environment) string { return filepath.Join(env.shortcutDir, shortcutFileName()) }

// hasShortcut dice si el acceso directo existe (en macOS es una carpeta .app).
func hasShortcut(env environment) bool {
	_, err := os.Stat(shortcutFile(env))
	return err == nil
}

// createShortcut crea el acceso directo a la copia del manager y lo anota en el registro.
func createShortcut(env environment, manager string, ui UI) error {
	file := shortcutFile(env)
	if err := os.MkdirAll(env.shortcutDir, 0o755); err != nil {
		return err
	}
	if err := writeShortcut(file, manager, env); err != nil {
		return fmt.Errorf(ui.Lang().text("no se pudo crear el acceso directo %s: %w", "could not create the shortcut %s: %w"), file, err)
	}
	ui.Info(fmt.Sprintf(ui.Lang().text("Acceso directo creado en %s", "Shortcut created at %s"), file))
	return recordInstallation(env, "", kindShortcut, file)
}

// removeShortcutFile borra el acceso directo; que ya no esté no es un error.
func removeShortcutFile(file string, lang language) error {
	if err := os.RemoveAll(file); err != nil && !errors.Is(err, fs.ErrNotExist) {
		return fmt.Errorf(lang.text("no se pudo quitar el acceso directo %s: %w", "could not remove the shortcut %s: %w"), file, err)
	}
	return nil
}
