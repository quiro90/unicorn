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
