package main

import (
	"errors"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"strings"
)

// PathManager agrega una carpeta al PATH del usuario. Es una interfaz para
// que los tests no toquen el PATH real.
type PathManager interface {
	// Add agrega dir al PATH si no estaba. Devuelve dónde quedó registrado
	// (el registro o el archivo rc) y si hizo un cambio.
	Add(dir string) (location string, changed bool, err error)
	// Remove quita dir del PATH si estaba.
	Remove(dir string) (location string, changed bool, err error)
	// Contains dice si dir ya está en el PATH del usuario.
	Contains(dir string) bool
}

// onPath dice si <home>/bin está en el PATH del usuario.
func onPath(env environment) bool { return env.path.Contains(binDir(env.home)) }

// samePath compara dos entradas del PATH; foldCase ignora mayúsculas (Windows).
func samePath(a, b string, foldCase bool) bool {
	a, b = filepath.Clean(a), filepath.Clean(b)
	if foldCase {
		return strings.EqualFold(a, b)
	}
	return a == b
}

// addToPathList agrega dir a una lista de rutas separada por sep, sin
// duplicarlo. Devuelve la lista resultante y si cambió.
func addToPathList(list, dir, sep string, foldCase bool) (string, bool) {
	for entry := range strings.SplitSeq(list, sep) {
		if entry != "" && samePath(entry, dir, foldCase) {
			return list, false
		}
	}
	if list == "" {
		return dir, true
	}
	return strings.TrimRight(list, sep) + sep + dir, true
}

// removeFromPathList quita dir de una lista de rutas separada por sep.
// Devuelve la lista resultante y si cambió.
func removeFromPathList(list, dir, sep string, foldCase bool) (string, bool) {
	var kept []string
	changed := false
	for entry := range strings.SplitSeq(list, sep) {
		if entry != "" && samePath(entry, dir, foldCase) {
			changed = true
			continue
		}
		kept = append(kept, entry)
	}
	return strings.Join(kept, sep), changed
}

const rcMarker = "# unicorn"

// rcPathManager agrega una línea marcada al rc del shell (Linux y macOS).
type rcPathManager struct{ rc, shell string }

func newRCPathManager(userHome, shell string) rcPathManager {
	return rcPathManager{rc: shellRC(userHome, shell), shell: filepath.Base(shell)}
}

// shellRC es el archivo rc del shell indicado (la variable SHELL).
func shellRC(userHome, shell string) string {
	switch filepath.Base(shell) {
	case "zsh":
		return filepath.Join(userHome, ".zshrc")
	case "bash":
		return filepath.Join(userHome, ".bashrc")
	case "fish":
		return filepath.Join(userHome, ".config", "fish", "config.fish")
	}
	return filepath.Join(userHome, ".profile")
}

// isUnicornLine reconoce la línea que agregó el manager para dir.
func isUnicornLine(line, dir string) bool {
	return strings.HasSuffix(strings.TrimSpace(line), rcMarker) && strings.Contains(line, dir)
}

func (m rcPathManager) line(dir string) string {
	if m.shell == "fish" {
		return fmt.Sprintf("fish_add_path %q %s", dir, rcMarker)
	}
	return fmt.Sprintf("export PATH=\"$PATH:%s\" %s", dir, rcMarker)
}

func (m rcPathManager) Add(dir string) (string, bool, error) {
	data, err := os.ReadFile(m.rc)
	if err != nil && !errors.Is(err, fs.ErrNotExist) {
		return m.rc, false, err
	}
	content := string(data)
	for line := range strings.SplitSeq(content, "\n") {
		if isUnicornLine(line, dir) {
			return m.rc, false, nil
		}
	}
	if content != "" && !strings.HasSuffix(content, "\n") {
		content += "\n"
	}
	if err := os.MkdirAll(filepath.Dir(m.rc), 0o755); err != nil {
		return m.rc, false, err
	}
	return m.rc, true, os.WriteFile(m.rc, []byte(content+m.line(dir)+"\n"), 0o644)
}

func (m rcPathManager) Contains(dir string) bool {
	data, err := os.ReadFile(m.rc)
	if err != nil {
		return false
	}
	for line := range strings.SplitSeq(string(data), "\n") {
		if isUnicornLine(line, dir) {
			return true
		}
	}
	return false
}

func (m rcPathManager) Remove(dir string) (string, bool, error) {
	data, err := os.ReadFile(m.rc)
	if errors.Is(err, fs.ErrNotExist) {
		return m.rc, false, nil
	}
	if err != nil {
		return m.rc, false, err
	}
	var kept []string
	changed := false
	for line := range strings.SplitSeq(string(data), "\n") {
		if isUnicornLine(line, dir) {
			changed = true
			continue
		}
		kept = append(kept, line)
	}
	if !changed {
		return m.rc, false, nil
	}
	return m.rc, true, os.WriteFile(m.rc, []byte(strings.Join(kept, "\n")), 0o644)
}
