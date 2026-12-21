package main

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestAddToPathList(t *testing.T) {
	list, changed := addToPathList("/usr/bin", "/home/u/.unicorn/bin", ":", false)
	if !changed || list != "/usr/bin:/home/u/.unicorn/bin" {
		t.Fatalf("lista inesperada: %q (changed=%v)", list, changed)
	}
	if again, changed := addToPathList(list, "/home/u/.unicorn/bin/", ":", false); changed || again != list {
		t.Fatalf("no debería duplicar: %q", again)
	}
	if list, changed := addToPathList("", "/x", ":", false); !changed || list != "/x" {
		t.Fatalf("lista vacía: %q", list)
	}
	if _, changed := addToPathList("/A/bin;/B", "/a/BIN", ";", true); changed {
		t.Fatal("con foldCase no debería distinguir mayúsculas")
	}
}

func TestRCPathManagerDoesNotDuplicate(t *testing.T) {
	home := t.TempDir()
	manager := newRCPathManager(home, "/bin/bash")
	bin := filepath.Join(home, ".unicorn", "bin")
	rc := filepath.Join(home, ".bashrc")
	if err := os.WriteFile(rc, []byte("alias a=b"), 0o644); err != nil {
		t.Fatal(err)
	}
	for i, wantChanged := range []bool{true, false} {
		_, changed, err := manager.Add(bin)
		if err != nil || changed != wantChanged {
			t.Fatalf("intento %d: changed=%v err=%v", i, changed, err)
		}
	}
	data, err := os.ReadFile(rc)
	if err != nil {
		t.Fatal(err)
	}
	if strings.Count(string(data), rcMarker) != 1 || !strings.HasPrefix(string(data), "alias a=b\n") {
		t.Fatalf("rc inesperado: %q", data)
	}
}

func TestShellRC(t *testing.T) {
	home := "/h"
	cases := map[string]string{
		"/bin/zsh":      filepath.Join(home, ".zshrc"),
		"/usr/bin/bash": filepath.Join(home, ".bashrc"),
		"":              filepath.Join(home, ".profile"),
	}
	for shell, want := range cases {
		if got := shellRC(home, shell); got != want {
			t.Errorf("shellRC(%q) = %q, se esperaba %q", shell, got, want)
		}
	}
}
