package main

import (
	"encoding/binary"
	"strings"
	"unsafe"

	"golang.org/x/sys/windows"
	"golang.org/x/sys/windows/registry"
)

// activeAdapters lista los adaptadores de video de este arranque: uno que se sacó del equipo deja su
// clave en el registro, pero acá no aparece.
const activeAdapters = `HARDWARE\DEVICEMAP\VIDEO`

// adapterVRAM es la memoria dedicada de cada adaptador activo. Una GPU integrada no la declara.
// `AdapterRAM` de WMI no sirve: tiene un tope de 4 GB.
func adapterVRAM() []int64 {
	devices, err := registry.OpenKey(registry.LOCAL_MACHINE, activeAdapters, registry.QUERY_VALUE)
	if err != nil {
		return nil
	}
	defer devices.Close()
	names, err := devices.ReadValueNames(-1)
	if err != nil {
		return nil
	}
	var out []int64
	for _, name := range names {
		path, _, err := devices.GetStringValue(name)
		if err != nil {
			continue
		}
		if n := declaredVRAM(path); n > 0 {
			out = append(out, n)
		}
	}
	return out
}

// declaredVRAM lee lo que declara un adaptador; 0 si no declara nada.
func declaredVRAM(path string) int64 {
	const root = `\registry\machine\`
	if len(path) <= len(root) || !strings.EqualFold(path[:len(root)], root) {
		return 0
	}
	key, err := registry.OpenKey(registry.LOCAL_MACHINE, path[len(root):], registry.QUERY_VALUE)
	if err != nil {
		return 0
	}
	defer key.Close()
	const value = "HardwareInformation.qwMemorySize"
	if n, _, err := key.GetIntegerValue(value); err == nil {
		return int64(n)
	}
	// algunos controladores lo guardan como binario
	if data, _, err := key.GetBinaryValue(value); err == nil && len(data) >= 8 {
		return int64(binary.LittleEndian.Uint64(data))
	}
	return 0
}

var installedMemory = windows.NewLazySystemDLL("kernel32.dll").NewProc("GetPhysicallyInstalledSystemMemory")

func totalRAM() int64 {
	var kilobytes uint64
	if installedMemory.Find() != nil {
		return 0
	}
	if ok, _, _ := installedMemory.Call(uintptr(unsafe.Pointer(&kilobytes))); ok == 0 {
		return 0
	}
	return int64(kilobytes) << 10
}
