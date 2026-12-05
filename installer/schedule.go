package main

import (
	"errors"
	"fmt"
	"io/fs"
	"os"
	"os/exec"
	"path/filepath"
	"strconv"
)

// La memoria de sesiones corre sola con una tarea del sistema a nivel usuario: tarea
// programada en Windows, temporizador de systemd de usuario en Linux y LaunchAgent en macOS.
// Cada vez lanza una corrida corta (`unicorn memory sessions`); si no hay nada listo, termina
// enseguida. En Windows la lanza el Manager con `--sessions`, que es una aplicación de ventana:
// `unicorn.exe` es de consola y abriría una ventana negra cada N minutos.

const (
	taskName      = "Unicorn session memory"
	systemdUnit   = "unicorn-sessions"
	launchAgentID = "dev.unicorn.sessions"
	// sessionsFlag hace que el Manager corra una vez la memoria de sesiones sin abrir ventana.
	sessionsFlag = "--sessions"
)

// sessionIntervals son los minutos entre corridas que se pueden elegir.
var sessionIntervals = []int{5, 15, 30, 60}

// scheduler da de alta y de baja la tarea; system corre un comando del sistema (los tests lo
// reemplazan y miran qué se pidió).
type scheduler struct {
	goos     string
	home     string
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

// install crea o reemplaza la tarea para que corra cada minutes minutos.
func (s scheduler) install(minutes int) error {
	switch s.goos {
	case "windows":
		manager := filepath.Join(binDir(s.home), managerName())
		run := `"` + manager + `" ` + sessionsFlag
		return s.system("schtasks", "/Create", "/F", "/TN", taskName, "/SC", "MINUTE",
			"/MO", strconv.Itoa(minutes), "/TR", run)
	case "darwin":
		plist := s.launchAgentPath()
		if err := writeFile(plist, []byte(launchAgent(unicornBin(s.home), minutes))); err != nil {
			return err
		}
		_ = s.system("launchctl", "bootout", s.launchTarget())
		return s.system("launchctl", "bootstrap", fmt.Sprintf("gui/%d", s.uid), plist)
	default:
		dir := s.systemdDir()
		service, timer := systemdUnits(unicornBin(s.home), minutes)
		if err := writeFile(filepath.Join(dir, systemdUnit+".service"), []byte(service)); err != nil {
			return err
		}
		if err := writeFile(filepath.Join(dir, systemdUnit+".timer"), []byte(timer)); err != nil {
			return err
		}
		if err := s.system("systemctl", "--user", "daemon-reload"); err != nil {
			return err
		}
		return s.system("systemctl", "--user", "enable", "--now", systemdUnit+".timer")
	}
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

// launchAgent corre al iniciar sesión (RunAtLoad) y cada minutes minutos, con prioridad baja.
func launchAgent(bin string, minutes int) string {
	return fmt.Sprintf(`<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>%s</string>
  <key>ProgramArguments</key>
  <array><string>%s</string><string>memory</string><string>sessions</string></array>
  <key>RunAtLoad</key><true/>
  <key>StartInterval</key><integer>%d</integer>
  <key>ProcessType</key><string>Background</string>
  <key>LowPriorityIO</key><true/>
</dict>
</plist>
`, launchAgentID, xmlEscape(bin), minutes*60)
}

// systemdUnits: el servicio corre una vez; el temporizador lo lanza al iniciar y cada minutes.
func systemdUnits(bin string, minutes int) (service, timer string) {
	service = fmt.Sprintf(`[Unit]
Description=Unicorn session memory

[Service]
Type=oneshot
ExecStart="%s" memory sessions
Nice=10
`, bin)
	timer = fmt.Sprintf(`[Unit]
Description=Unicorn session memory every %d minutes

[Timer]
OnStartupSec=5min
OnUnitActiveSec=%dmin

[Install]
WantedBy=timers.target
`, minutes, minutes)
	return service, timer
}

func xmlEscape(s string) string {
	var out []byte
	for _, r := range []byte(s) {
		switch r {
		case '&':
			out = append(out, "&amp;"...)
		case '<':
			out = append(out, "&lt;"...)
		case '>':
			out = append(out, "&gt;"...)
		default:
			out = append(out, r)
		}
	}
	return string(out)
}

func removeIfExists(path string) error {
	err := os.Remove(path)
	if errors.Is(err, fs.ErrNotExist) {
		return nil
	}
	return err
}
