package main

import (
	"fmt"
	"os/exec"
	"slices"
)

// Cuándo corre la memoria de sesiones: los intervalos que se ofrecen y las corridas a pedido. La
// tarea del sistema la da de alta schedule.go.

// sessionIntervals son los minutos entre corridas que se pueden elegir; la ventana los recibe en
// SessionsStatus.
var sessionIntervals = []int{5, 15, 30, 60}

const defaultInterval = 15

// checkInterval rechaza un intervalo que la tarea programada no ofrece.
func checkInterval(minutes int, lang language) error {
	if validInterval(minutes) {
		return nil
	}
	return fmt.Errorf(lang.text("el intervalo tiene que ser uno de %v minutos", "the interval must be one of %v minutes"), sessionIntervals)
}

func validInterval(minutes int) bool { return slices.Contains(sessionIntervals, minutes) }

// SessionsSetInterval cambia cada cuántos minutos corre (si está activada, reprograma).
func (s *ManagerService) SessionsSetInterval(minutes int) error {
	if err := checkInterval(minutes, initialLanguage(s.env)); err != nil {
		return err
	}
	if !readSessionsConfig(s.env.home).enabled {
		setup := readSessionsSetup(s.env.home)
		setup.Interval = minutes
		return writeSessionsSetup(s.env.home, setup)
	}
	return s.setInterval(minutes)
}

func (s *ManagerService) setInterval(minutes int) error {
	setup := readSessionsSetup(s.env.home)
	setup.Interval = minutes
	if err := writeSessionsSetup(s.env.home, setup); err != nil {
		return err
	}
	// en Windows la tarea lanza la copia del manager de <home>/bin: tiene que existir
	if s.env.schedule.goos == "windows" {
		if _, err := copySelf(s.env.home, s.env.self, initialLanguage(s.env)); err != nil {
			return err
		}
	}
	return s.env.schedule.install(minutes)
}

// SessionsRunNow lanza una corrida desprendida y vuelve enseguida.
func (s *ManagerService) SessionsRunNow() error {
	return s.env.cli.start(s.env.home, "memory", "sessions")
}

// SessionsCancel termina la corrida en curso: lo guardado por bloque queda completo.
func (s *ManagerService) SessionsCancel() error {
	status, err := s.SessionsStatus()
	if err != nil || status.Running == nil {
		return err
	}
	return s.env.cli.kill(int(*status.Running))
}

// runSessionsOnce es lo que hace el Manager con --sessions (la tarea programada de Windows):
// una corrida sin ventana, y termina.
func runSessionsOnce(home string) {
	cmd := exec.Command(unicornBin(home), "memory", "sessions")
	hideWindow(cmd)
	_ = cmd.Run()
}
