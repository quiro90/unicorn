//go:build !windows

package main

import (
	"os"
	"runtime"
)

func adapterVRAM() []int64 { return amdVRAM("/sys/class/drm") }

func totalRAM() int64 {
	if runtime.GOOS == "darwin" {
		n, _ := positive(commandOutput("sysctl", "-n", "hw.memsize"))
		return n
	}
	data, _ := os.ReadFile("/proc/meminfo")
	return memTotal(string(data))
}
