//go:build linux

package main

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestWriteShortcutCopiesThePayloadLogoAsIcon(t *testing.T) {
	env, _ := testEnvironment(t)
	if err := os.MkdirAll(binDir(env.home), 0o755); err != nil {
		t.Fatal(err)
	}
	file := filepath.Join(env.shortcutDir, shortcutFileName())
	if err := writeShortcut(file, "/opt/unicorn-manager", env); err != nil {
		t.Fatal(err)
	}
	icon := filepath.Join(binDir(env.home), "unicorn-manager.png")
	if got, _ := os.ReadFile(icon); string(got) != "logo falso" {
		t.Fatalf("ícono = %q, quiero el logo del payload", got)
	}
	entry, _ := os.ReadFile(file)
	if !strings.Contains(string(entry), "Icon="+icon) {
		t.Fatalf(".desktop sin el ícono:\n%s", entry)
	}
}
