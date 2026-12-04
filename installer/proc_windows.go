//go:build windows

package main

import (
	"os/exec"
	"syscall"
)

// hideWindow evita que un comando de consola abra una ventana negra encima del manager, que es
// una aplicación gráfica sin consola propia.
func hideWindow(cmd *exec.Cmd) {
	cmd.SysProcAttr = &syscall.SysProcAttr{HideWindow: true, CreationFlags: 0x08000000} // CREATE_NO_WINDOW
}

// startDetached lanza cmd sin ventana, en su propio grupo, con prioridad baja y, si se puede,
// fuera del job del Manager: cerrar el Manager no corta una exploración.
func startDetached(cmd *exec.Cmd) error {
	const (
		createNewProcessGroup  = 0x00000200
		belowNormalPriority    = 0x00004000
		createBreakawayFromJob = 0x01000000
		createNoWindow         = 0x08000000
	)
	flags := uint32(createNewProcessGroup | belowNormalPriority | createNoWindow)
	cmd.SysProcAttr = &syscall.SysProcAttr{HideWindow: true, CreationFlags: flags | createBreakawayFromJob}
	if err := cmd.Start(); err == nil {
		return nil
	}
	// un job que no permite salir: igual se lanza, adentro del job
	cmd.SysProcAttr = &syscall.SysProcAttr{HideWindow: true, CreationFlags: flags}
	cmd.Process = nil
	return cmd.Start()
}
