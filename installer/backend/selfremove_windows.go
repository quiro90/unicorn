//go:build windows

package main

import (
	"os/exec"
	"syscall"
)

// removeAfterExit borra dir unos segundos después, cuando este proceso (que está dentro) ya
// terminó: Windows no deja borrar un ejecutable en uso.
func removeAfterExit(dir string) error {
	cmd := exec.Command("cmd.exe")
	cmd.SysProcAttr = &syscall.SysProcAttr{
		CmdLine:       `cmd.exe /C ping -n 3 127.0.0.1 >NUL & rmdir /S /Q "` + dir + `"`,
		HideWindow:    true,
		CreationFlags: 0x00000008 | 0x00000200, // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP
	}
	return cmd.Start()
}
