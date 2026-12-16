//go:build windows

package main

import (
	"fmt"
	"os/exec"
	"strconv"
	"strings"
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
	// un job que no permite salir: igual se lanza, adentro del job. Un Cmd que ya intentó Start
	// no se puede reusar: se arma otro igual.
	again := exec.Command(cmd.Path, cmd.Args[1:]...)
	again.Env, again.Dir = cmd.Env, cmd.Dir
	again.Stdin, again.Stdout, again.Stderr = cmd.Stdin, cmd.Stdout, cmd.Stderr
	again.SysProcAttr = &syscall.SysProcAttr{HideWindow: true, CreationFlags: flags}
	if err := again.Start(); err != nil {
		return err
	}
	// la copia comparte los punteros de again (proceso y salidas): quien llamó sigue usando cmd
	*cmd = *again
	return nil
}

// killTree termina pid y los procesos que lanzó. La corrida de sesiones lanza llama-server: matar
// solo a la corrida lo deja vivo, con el modelo en memoria y sus archivos abiertos, y en Windows
// eso impide borrar ~/.unicorn al desinstalar.
func killTree(pid int) error {
	cmd := exec.Command("taskkill", "/PID", strconv.Itoa(pid), "/T", "/F")
	hideWindow(cmd)
	if out, err := cmd.CombinedOutput(); err != nil {
		return fmt.Errorf("taskkill %d: %w: %s", pid, err, strings.TrimSpace(string(out)))
	}
	return nil
}
