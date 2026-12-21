//go:build windows

package main

import (
	"path/filepath"
	"runtime"

	"golang.org/x/sys/windows"

	"github.com/go-ole/go-ole"
	"github.com/go-ole/go-ole/oleutil"
)

func shortcutFileName() string { return shortcutTitle + ".lnk" }

// defaultDesktopDir es el Escritorio real del usuario: puede estar redirigido (OneDrive), por
// eso se pregunta al sistema y no se arma con el home.
func defaultDesktopDir(userHome string, _ func(string) string) string {
	if dir, err := windows.KnownFolderPath(windows.FOLDERID_Desktop, 0); err == nil && dir != "" {
		return dir
	}
	return filepath.Join(userHome, "Desktop")
}

// defaultShortcutDir es la carpeta de programas del Menú Inicio del usuario.
func defaultShortcutDir(userHome string, getenv func(string) string) string {
	appData := getenv("APPDATA")
	if appData == "" {
		appData = filepath.Join(userHome, "AppData", "Roaming")
	}
	return filepath.Join(appData, "Microsoft", "Windows", "Start Menu", "Programs")
}

// writeShortcut crea el .lnk con el objeto COM WScript.Shell, el mismo que usan los scripts
// de Windows; go-ole ya viene con Wails. COM se inicializa en un hilo fijo propio porque el
// hilo de quien llama puede tener otro modelo de apartamento.
func writeShortcut(file, target string, _ environment) error {
	done := make(chan error, 1)
	go func() {
		runtime.LockOSThread()
		defer runtime.UnlockOSThread()
		done <- saveLink(file, target)
	}()
	return <-done
}

func saveLink(file, target string) error {
	if err := ole.CoInitializeEx(0, ole.COINIT_APARTMENTTHREADED); err != nil {
		return err
	}
	defer ole.CoUninitialize()
	unknown, err := oleutil.CreateObject("WScript.Shell")
	if err != nil {
		return err
	}
	defer unknown.Release()
	shell, err := unknown.QueryInterface(ole.IID_IDispatch)
	if err != nil {
		return err
	}
	defer shell.Release()
	created, err := oleutil.CallMethod(shell, "CreateShortcut", file)
	if err != nil {
		return err
	}
	link := created.ToIDispatch()
	defer link.Release()
	for name, value := range map[string]string{
		"TargetPath":       target,
		"WorkingDirectory": filepath.Dir(target),
		"IconLocation":     target + ",0",
		"Description":      shortcutTitle,
	} {
		if _, err := oleutil.PutProperty(link, name, value); err != nil {
			return err
		}
	}
	_, err = oleutil.CallMethod(link, "Save")
	return err
}
