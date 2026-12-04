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
