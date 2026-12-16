package main

import (
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"testing/iotest"
	"time"
)

// keepInUse simula un .old en uso: una carpeta con contenido no se puede borrar en ningún sistema.
func keepInUse(t *testing.T, path string) {
	t.Helper()
	if err := os.MkdirAll(path, 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(path, "x"), []byte("x"), 0o644); err != nil {
		t.Fatal(err)
	}
}

func TestReplaceExecutableWithoutPrevious(t *testing.T) {
	target := filepath.Join(t.TempDir(), "unicorn.exe")
	if err := replaceExecutable(target, strings.NewReader("nuevo")); err != nil {
		t.Fatal(err)
	}
	if got := readText(t, target); got != "nuevo" {
		t.Fatalf("contenido = %q", got)
	}
	if left := oldExecutables(filepath.Dir(target)); len(left) != 0 {
		t.Fatalf("quedaron apartados: %v", left)
	}
}

func TestReplaceExecutableMovesPreviousAsideAndRemovesIt(t *testing.T) {
	target := filepath.Join(t.TempDir(), "unicorn.exe")
	writeText(t, target, "viejo")
	if err := replaceExecutable(target, strings.NewReader("nuevo")); err != nil {
		t.Fatal(err)
	}
	if got := readText(t, target); got != "nuevo" {
		t.Fatalf("contenido = %q", got)
	}
	if left := oldExecutables(filepath.Dir(target)); len(left) != 0 {
		t.Fatalf("quedaron apartados: %v", left)
	}
}

func TestReplaceExecutableUsesNextFreeOldName(t *testing.T) {
	target := filepath.Join(t.TempDir(), "unicorn.exe")
	writeText(t, target, "viejo")
	keepInUse(t, target+".old")
	if err := replaceExecutable(target, strings.NewReader("nuevo")); err != nil {
		t.Fatal(err)
	}
	if got := readText(t, target); got != "nuevo" {
		t.Fatalf("contenido = %q", got)
	}
	if !dirExists(target + ".old") {
		t.Fatal("el .old en uso no debería tocarse")
	}
	// el viejo pasó por .old-2 y, libre, se borró enseguida
	if occupied(target + ".old-2") {
		t.Fatal("el apartado libre debería haberse borrado")
	}
}

func TestReplaceExecutableRestoresPreviousOnWriteError(t *testing.T) {
	target := filepath.Join(t.TempDir(), "unicorn.exe")
	writeText(t, target, "viejo")
	failing := iotest.ErrReader(errors.New("sin espacio"))
	if err := replaceExecutable(target, failing); err == nil {
		t.Fatal("se esperaba el error de escritura")
	}
	if got := readText(t, target); got != "viejo" {
		t.Fatalf("el viejo no volvió a su nombre: %q", got)
	}
}

func TestRemoveOldExecutablesKeepsInUseAndOtherFiles(t *testing.T) {
	dir := t.TempDir()
	for _, name := range []string{"unicorn.exe.old", "unicorn-manager.exe.old-3", "unicorn.exe", "notas.txt"} {
		writeText(t, filepath.Join(dir, name), "x")
	}
	keepInUse(t, filepath.Join(dir, "unicorn.exe.old-2"))

	if left := removeOldExecutables(dir); left != 1 {
		t.Fatalf("quedaron %d, se esperaba 1 (el que está en uso)", left)
	}
	for _, gone := range []string{"unicorn.exe.old", "unicorn-manager.exe.old-3"} {
		if occupied(filepath.Join(dir, gone)) {
			t.Fatalf("%s debería haberse borrado", gone)
		}
	}
	for _, kept := range []string{"unicorn.exe", "notas.txt", "unicorn.exe.old-2"} {
		if !occupied(filepath.Join(dir, kept)) {
			t.Fatalf("%s no debería haberse borrado", kept)
		}
	}
}

func TestCleanupUntilEmptyStopsWhenFreed(t *testing.T) {
	dir := t.TempDir()
	inUse := filepath.Join(dir, "unicorn.exe.old")
	keepInUse(t, inUse)
	checks := 0
	// a la segunda vuelta el proceso que lo usaba ya terminó
	replaced := func() bool {
		checks++
		if checks == 2 {
			_ = os.RemoveAll(inUse)
		}
		return false
	}
	cleanupUntilEmpty(dir, time.Millisecond, time.Minute, replaced)
	if occupied(inUse) || checks != 2 {
		t.Fatalf("checks = %d, quedó en uso: %v", checks, occupied(inUse))
	}
}

// Con un intervalo de una hora, si el bucle durmiera aunque sea una vez el test no terminaría.
func TestCleanupUntilEmptyStopsWhenReplaced(t *testing.T) {
	dir := t.TempDir()
	keepInUse(t, filepath.Join(dir, "unicorn.exe.old"))
	checks := 0
	cleanupUntilEmpty(dir, time.Hour, time.Hour, func() bool { checks++; return true })
	if checks != 1 {
		t.Fatalf("checks = %d, debería cortar en la primera vuelta", checks)
	}
}

func TestCleanupUntilEmptyStopsAtLimit(t *testing.T) {
	dir := t.TempDir()
	keepInUse(t, filepath.Join(dir, "unicorn.exe.old"))
	checks := 0
	cleanupUntilEmpty(dir, time.Hour, 0, func() bool { checks++; return false })
	if checks != 0 {
		t.Fatalf("checks = %d, con el plazo vencido no debería seguir", checks)
	}
}

func TestReplacedCheckDetectsMovedAside(t *testing.T) {
	path := filepath.Join(t.TempDir(), "unicorn-manager.exe")
	writeText(t, path, "corriendo")
	replaced := replacedCheck(path)
	if replaced() {
		t.Fatal("recién arrancado no fue reemplazado")
	}
	if err := replaceExecutable(path, strings.NewReader("nuevo")); err != nil {
		t.Fatal(err)
	}
	if !replaced() {
		t.Fatal("después de actualizar debería verse reemplazado")
	}
}

func TestInstallStartsCleanupOnlyWhenOldExecutablesRemain(t *testing.T) {
	env, _ := testEnvironment(t)
	bin := binDir(env.home)
	manager := filepath.Join(bin, managerName())
	writeText(t, manager, "manager")
	var started []string
	env.startCleanup = func(path string) error { started = append(started, path); return nil }

	if err := installPrograms(env, &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	if len(started) != 0 {
		t.Fatalf("sin apartados en uso no hace falta limpiador: %v", started)
	}

	keepInUse(t, filepath.Join(bin, binaryName()+".old"))
	cleanupLater(env, manager)
	if len(started) != 1 || started[0] != manager {
		t.Fatalf("limpiador lanzado = %v, se esperaba %s", started, manager)
	}
}
