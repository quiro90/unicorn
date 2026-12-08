package main

import (
	"errors"
	"fmt"
	"io/fs"
	"os"
	"os/exec"
	"path/filepath"
	"unicode/utf16"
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
		// con XML y no con /SC MINUTE: los valores por defecto de schtasks no la lanzan con
		// batería y la cortan al desenchufar. Si conviene correr lo decide la corrida (batería,
		// RAM libre), igual que en Linux y macOS.
		file := filepath.Join(s.home, "tmp", "unicorn-sessions-task.xml")
		if err := writeFile(file, utf16WithBOM(windowsTask(filepath.Join(binDir(s.home), managerName()), minutes))); err != nil {
			return err
		}
		defer os.Remove(file)
		return s.system("schtasks", "/Create", "/F", "/TN", taskName, "/XML", file)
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

// windowsTask es la tarea de Windows: cada minutes minutos mientras la sesión del usuario está
// abierta (también después de reiniciar), con batería o sin ella, una sola instancia y prioridad
// baja. El inicio en el pasado hace que repita desde ya; StartWhenAvailable recupera la que se
// perdió con el equipo apagado, como RunAtLoad en macOS y OnStartupSec en Linux. El límite de
// 3 h es una red de seguridad, no un tope: la corrida se corta sola (tanda de `max_minutes` y,
// con la PC inactiva, hasta `pace::AWAY_BUDGET` = 2 h, más el bloque en curso); si el
// Programador la cortara antes, perdería el bloque a medias.
func windowsTask(manager string, minutes int) string {
	return fmt.Sprintf(`<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>Unicorn session memory</Description></RegistrationInfo>
  <Triggers>
    <TimeTrigger>
      <StartBoundary>2000-01-01T00:00:00</StartBoundary>
      <Repetition><Interval>PT%dM</Interval><StopAtDurationEnd>false</StopAtDurationEnd></Repetition>
      <Enabled>true</Enabled>
    </TimeTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author"><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <StartWhenAvailable>true</StartWhenAvailable>
    <RunOnlyIfNetworkAvailable>false</RunOnlyIfNetworkAvailable>
    <IdleSettings><StopOnIdleEnd>false</StopOnIdleEnd><RestartOnIdle>false</RestartOnIdle></IdleSettings>
    <RunOnlyIfIdle>false</RunOnlyIfIdle>
    <ExecutionTimeLimit>PT3H</ExecutionTimeLimit>
    <Priority>7</Priority>
    <Enabled>true</Enabled>
  </Settings>
  <Actions Context="Author">
    <Exec><Command>%s</Command><Arguments>%s</Arguments></Exec>
  </Actions>
</Task>
`, minutes, xmlEscape(manager), sessionsFlag)
}

// utf16WithBOM codifica text como lo lee schtasks /XML.
func utf16WithBOM(text string) []byte {
	out := []byte{0xFF, 0xFE}
	for _, unit := range utf16.Encode([]rune(text)) {
		out = append(out, byte(unit), byte(unit>>8))
	}
	return out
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
