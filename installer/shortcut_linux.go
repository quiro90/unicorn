//go:build linux

package main

import (
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
)

func shortcutFileName() string { return "unicorn-manager.desktop" }

func defaultDesktopDir(userHome string, getenv func(string) string) string {
	return xdgDesktopDir(userHome, getenv)
}

// defaultShortcutDir es la carpeta de aplicaciones del usuario (XDG).
func defaultShortcutDir(userHome string, getenv func(string) string) string {
	data := getenv("XDG_DATA_HOME")
	if data == "" {
		data = filepath.Join(userHome, ".local", "share")
	}
	return filepath.Join(data, "applications")
}

// writeShortcut escribe el .desktop; el ícono, el logo del payload, queda junto a la copia
// del manager. Ejecutable: los escritorios (GNOME, KDE) no lanzan un .desktop del Escritorio
// que no lo sea.
func writeShortcut(file, target string, env environment) error {
	logo, err := fs.ReadFile(env.payload, logoFileName)
	if err != nil {
		return fmt.Errorf("payload/%s: %w", logoFileName, err)
	}
	icon := filepath.Join(binDir(env.home), "unicorn-manager.png")
	if err := os.WriteFile(icon, logo, 0o644); err != nil {
		return err
	}
	entry := fmt.Sprintf("[Desktop Entry]\nType=Application\nName=%s\nExec=%q\nIcon=%s\nTerminal=false\nCategories=Development;Utility;\n",
		shortcutTitle, target, icon)
	if err := os.WriteFile(file, []byte(entry), 0o755); err != nil {
		return err
	}
	return os.Chmod(file, 0o755)
}
