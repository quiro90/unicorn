package main

import (
	"errors"
	"fmt"
	"io"
	"io/fs"
	"os"
	"os/exec"
	"path/filepath"
	"time"
)

const (
	// cleanupFlag hace que el Manager solo reintente borrar los ejecutables apartados, sin ventana.
	cleanupFlag = "--cleanup-old"
	// oldSuffix marca un ejecutable apartado al actualizar.
	oldSuffix       = ".old"
	cleanupInterval = 30 * time.Second
	cleanupLimit    = 24 * time.Hour
)

// replaceExecutable copia source a target aunque el viejo esté corriendo: Windows no deja pisar
// ni borrar un ejecutable en uso, pero sí renombrarlo. El viejo se aparta como .old, los
// procesos que ya corrían siguen con él y los que arrancan después usan el nuevo.
func replaceExecutable(target string, source io.Reader) error {
	old, err := moveAside(target)
	if err != nil {
		return err
	}
	err = writeAtomic(target, 0o755, func(file *os.File) error {
		_, err := io.Copy(file, source)
		return err
	})
	if err != nil {
		if old != "" {
			_ = os.Rename(old, target) // sin el nuevo, mejor el viejo que nada
		}
		return err
	}
	if old != "" {
		_ = os.Remove(old) // en uso no se puede: queda para la limpieza
	}
	return nil
}

// moveAside renombra target a un nombre .old libre y lo devuelve; "" si target no existe.
func moveAside(target string) (string, error) {
	if !fileExists(target) {
		return "", nil
	}
	old := freeOldName(target)
	if err := os.Rename(target, old); err != nil {
		return "", err
	}
	return old, nil
}

// freeOldName es <target>.old, o <target>.old-N si un .old anterior sigue en uso.
func freeOldName(target string) string {
	name := target + oldSuffix
	for n := 2; occupied(name); n++ {
		name = fmt.Sprintf("%s%s-%d", target, oldSuffix, n)
	}
	return name
}

// occupied dice si ya hay algo con ese nombre, sea lo que sea: no se puede renombrar encima.
func occupied(path string) bool {
	_, err := os.Lstat(path)
	return err == nil
}

// removeOldExecutables borra los ejecutables apartados de dir y devuelve cuántos quedaron. Uno
// en uso no se puede borrar todavía: se ignora sin aviso y se reintenta en la próxima limpieza.
func removeOldExecutables(dir string) int {
	left := 0
	for _, path := range oldExecutables(dir) {
		if err := os.Remove(path); err != nil && !errors.Is(err, fs.ErrNotExist) {
			left++
		}
	}
	return left
}

func oldExecutables(dir string) []string {
	var out []string
	for _, pattern := range []string{"*" + oldSuffix, "*" + oldSuffix + "-*"} {
		matches, _ := filepath.Glob(filepath.Join(dir, pattern))
		out = append(out, matches...)
	}
	return out
}

// cleanupUntilEmpty reintenta la limpieza hasta que no quede nada o se cumpla limit: un .old
// se libera cuando termina el último proceso que lo usaba, que puede tardar horas. Si una
// actualización nueva apartó a este mismo proceso (replaced), su limpiador toma la posta.
func cleanupUntilEmpty(dir string, interval, limit time.Duration, replaced func() bool) {
	deadline := time.Now().Add(limit)
	for removeOldExecutables(dir) > 0 && time.Now().Before(deadline) && !replaced() {
		time.Sleep(interval)
	}
}

// replacedCheck dice si path ya no es el ejecutable que corre (una actualización lo apartó).
func replacedCheck(path string) func() bool {
	running, err := os.Stat(path)
	return func() bool {
		current, errNow := os.Stat(path)
		return err != nil || errNow != nil || !os.SameFile(running, current)
	}
}

// startCleanup lanza el Manager instalado, oculto y desprendido, para que borre los .old que
// quedaron en uso cuando se liberen. Sigue aunque se cierre el Manager que actualizó.
func startCleanup(manager string) error {
	cmd := exec.Command(manager, cleanupFlag)
	cmd.Dir = filepath.Dir(manager)
	if err := startDetached(cmd); err != nil {
		return err
	}
	return cmd.Process.Release()
}
