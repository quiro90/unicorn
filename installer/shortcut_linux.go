//go:build linux

package main

import (
	"fmt"
	"os"
	"path/filepath"
)

func shortcutFileName() string { return "unicorn-manager.desktop" }

// defaultShortcutDir es la carpeta de aplicaciones del usuario (XDG).
func defaultShortcutDir(userHome string, getenv func(string) string) string {
	data := getenv("XDG_DATA_HOME")
	if data == "" {
		data = filepath.Join(userHome, ".local", "share")
	}
	return filepath.Join(data, "applications")
}

// writeShortcut escribe el .desktop; el ícono queda junto a la copia del manager.
func writeShortcut(file, target, home string) error {
	icon := filepath.Join(binDir(home), "unicorn-manager.png")
	if err := os.WriteFile(icon, appIcon, 0o644); err != nil {
		return err
	}
	entry := fmt.Sprintf("[Desktop Entry]\nType=Application\nName=%s\nExec=%q\nIcon=%s\nTerminal=false\nCategories=Development;Utility;\n",
		shortcutTitle, target, icon)
	return os.WriteFile(file, []byte(entry), 0o644)
}
