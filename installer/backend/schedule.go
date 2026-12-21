package main

import (
	"errors"
	"fmt"
	"os/exec"
	"path/filepath"
)

// La tarea del sistema que dejaron las versiones con memoria de sesiones: tarea programada en
// Windows, temporizador de systemd de usuario en Linux y LaunchAgent en macOS. Unicorn ya no la
// crea; desinstalar la detecta y la quita solo si la persona elige borrar los restos de versiones
// anteriores (legacy.go).

const (
	taskName      = "Unicorn session memory"
	systemdUnit   = "unicorn-sessions"
	launchAgentID = "dev.unicorn.sessions"
	// legacyTaskFlag es el argumento con el que la tarea vieja de Windows lanza el Manager.
	legacyTaskFlag = "--sessions"
)

// scheduler mira y quita la tarea; system corre un comando del sistema (los tests lo reemplazan
// y miran qué se pidió).
type scheduler struct {
	goos     string
	userHome string
	uid      int
	system   func(name string, args ...string) error
}

func defaultSystem(name string, args ...string) error {
	cmd := exec.Command(name, args...)
	hideWindow(cmd)
	out, err := cmd.CombinedOutput()
	if err != nil && len(out) > 0 {
		return fmt.Errorf("%s: %s", name, out)
	}
	return err
}

// remove quita la tarea; si no estaba, no es un error.
func (s scheduler) remove() error {
	switch s.goos {
	case "windows":
		if !s.installed() {
			return nil
		}
		return s.system("schtasks", "/Delete", "/F", "/TN", taskName)
	case "darwin":
		_ = s.system("launchctl", "bootout", s.launchTarget())
		return removeIfExists(s.launchAgentPath())
	default:
		timer := filepath.Join(s.systemdDir(), systemdUnit+".timer")
		if !fileExists(timer) {
			return nil
		}
		_ = s.system("systemctl", "--user", "disable", "--now", systemdUnit+".timer")
		err := errors.Join(removeIfExists(timer),
			removeIfExists(filepath.Join(s.systemdDir(), systemdUnit+".service")))
		_ = s.system("systemctl", "--user", "daemon-reload")
		return err
	}
}

// installed dice si la tarea existe.
func (s scheduler) installed() bool {
	switch s.goos {
	case "windows":
		return s.system("schtasks", "/Query", "/TN", taskName) == nil
	case "darwin":
		return fileExists(s.launchAgentPath())
	default:
		return fileExists(filepath.Join(s.systemdDir(), systemdUnit+".timer"))
	}
}

func (s scheduler) launchAgentPath() string {
	return filepath.Join(s.userHome, "Library", "LaunchAgents", launchAgentID+".plist")
}

func (s scheduler) launchTarget() string { return fmt.Sprintf("gui/%d/%s", s.uid, launchAgentID) }

func (s scheduler) systemdDir() string {
	return filepath.Join(s.userHome, ".config", "systemd", "user")
}
