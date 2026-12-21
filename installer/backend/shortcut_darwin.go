//go:build darwin

package main

import (
	"fmt"
	"os"
	"path/filepath"
)

func shortcutFileName() string { return shortcutTitle + ".app" }

// defaultDesktopDir es el Escritorio; ahí va el mismo .app mínimo (un enlace al manager).
func defaultDesktopDir(userHome string, _ func(string) string) string {
	return filepath.Join(userHome, "Desktop")
}

// defaultShortcutDir es la carpeta de aplicaciones del usuario.
func defaultShortcutDir(userHome string, _ func(string) string) string {
	return filepath.Join(userHome, "Applications")
}

// writeShortcut arma un .app mínimo cuyo ejecutable es un enlace a la copia del manager, así
// Launchpad y Spotlight lo encuentran sin duplicar el binario. Sin verificar en una Mac real.
func writeShortcut(file, target string, _ environment) error {
	contents := filepath.Join(file, "Contents")
	macOS := filepath.Join(contents, "MacOS")
	if err := os.MkdirAll(macOS, 0o755); err != nil {
		return err
	}
	link := filepath.Join(macOS, "unicorn-manager")
	_ = os.Remove(link)
	if err := os.Symlink(target, link); err != nil {
		return err
	}
	plist := fmt.Sprintf(`<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>%s</string>
<key>CFBundleIdentifier</key><string>com.quiro90.unicorn-manager</string>
<key>CFBundleExecutable</key><string>unicorn-manager</string>
<key>CFBundlePackageType</key><string>APPL</string>
</dict></plist>
`, shortcutTitle)
	return os.WriteFile(filepath.Join(contents, "Info.plist"), []byte(plist), 0o644)
}
