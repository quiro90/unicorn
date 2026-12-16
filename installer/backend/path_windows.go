//go:build windows

package main

import (
	"errors"
	"unsafe"

	"golang.org/x/sys/windows"
	"golang.org/x/sys/windows/registry"
)

const (
	environmentKey  = `Environment`
	pathValue       = "Path"
	wmSettingChange = 0x001A
	smtoAbortIfHung = 0x0002
)

// registryPathManager edita el PATH de usuario en HKCU\Environment.
type registryPathManager struct{}

func newPathManager(string) PathManager { return registryPathManager{} }

func (registryPathManager) Add(dir string) (string, bool, error) {
	return editRegistryPath(func(list string) (string, bool) { return addToPathList(list, dir, ";", true) })
}

func (registryPathManager) Remove(dir string) (string, bool, error) {
	return editRegistryPath(func(list string) (string, bool) { return removeFromPathList(list, dir, ";", true) })
}

func (registryPathManager) Contains(dir string) bool {
	key, err := registry.OpenKey(registry.CURRENT_USER, environmentKey, registry.QUERY_VALUE)
	if err != nil {
		return false
	}
	defer key.Close()
	current, _, err := key.GetStringValue(pathValue)
	if err != nil {
		return false
	}
	_, missing := addToPathList(current, dir, ";", true)
	return !missing
}

// editRegistryPath aplica edit al PATH de usuario y lo guarda si cambió.
func editRegistryPath(edit func(list string) (string, bool)) (string, bool, error) {
	const location = `HKCU\Environment\Path`
	key, err := registry.OpenKey(registry.CURRENT_USER, environmentKey, registry.QUERY_VALUE|registry.SET_VALUE)
	if err != nil {
		return location, false, err
	}
	defer key.Close()

	current, valueType, err := key.GetStringValue(pathValue)
	if err != nil && !errors.Is(err, registry.ErrNotExist) {
		return location, false, err
	}
	updated, changed := edit(current)
	if !changed {
		return location, false, nil
	}
	// Conserva el tipo: con REG_EXPAND_SZ las variables como %USERPROFILE% siguen funcionando.
	if valueType == registry.SZ {
		err = key.SetStringValue(pathValue, updated)
	} else {
		err = key.SetExpandStringValue(pathValue, updated)
	}
	if err != nil {
		return location, false, err
	}
	broadcastEnvironmentChange()
	return location, true, nil
}

// broadcastEnvironmentChange avisa a las ventanas abiertas (el Explorador, por
// ejemplo) que el entorno cambió. Si falla, el PATH igual queda guardado.
func broadcastEnvironmentChange() {
	environment, err := windows.UTF16PtrFromString("Environment")
	if err != nil {
		return
	}
	proc := windows.NewLazySystemDLL("user32.dll").NewProc("SendMessageTimeoutW")
	var result uintptr
	hwndBroadcast := uintptr(0xFFFF)
	_, _, _ = proc.Call(hwndBroadcast, wmSettingChange, 0, uintptr(unsafe.Pointer(environment)),
		smtoAbortIfHung, 5000, uintptr(unsafe.Pointer(&result)))
}
