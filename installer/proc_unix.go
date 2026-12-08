//go:build !windows

package main

import (
	"os/exec"
	"syscall"
)

// hideWindow: fuera de Windows un comando hijo no abre ventanas.
func hideWindow(*exec.Cmd) {}

// startDetached lanza cmd en su propia sesión (cerrar el Manager no lo corta) y le baja la
// prioridad.
func startDetached(cmd *exec.Cmd) error {
	cmd.SysProcAttr = &syscall.SysProcAttr{Setsid: true}
	if err := cmd.Start(); err != nil {
		return err
	}
	_ = syscall.Setpriority(syscall.PRIO_PROCESS, cmd.Process.Pid, 10)
	return nil
}

// killTree termina el grupo de procesos de pid: la corrida de sesiones y el llama-server que
// lanzó (matar solo a la corrida lo deja vivo con el modelo en memoria). Lo lanzado con
// startDetached y las tareas de systemd y launchd encabezan su propio grupo; si pid no encabeza
// ninguno, se termina solo a él.
func killTree(pid int) error {
	if err := syscall.Kill(-pid, syscall.SIGKILL); err == nil {
		return nil
	}
	return syscall.Kill(pid, syscall.SIGKILL)
}
