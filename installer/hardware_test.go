package main

import (
	"path/filepath"
	"slices"
	"testing"
)

func TestTheBigModelIsOnlyRecommendedWithRoomToSpare(t *testing.T) {
	for _, tc := range []struct {
		name, accel string
		hw          hardware
		model       string
		reason      string
	}{
		{"Iris Xe con 40 GB", "vulkan", hardware{ram: 40 * gib}, "light", reasonNoGPU},
		{"RTX de 12 GB", "vulkan", hardware{ram: 32 * gib, vram: 12282 << 20}, "big", reasonGPU},
		{"RTX de 12 GB con 16 de RAM en Linux", "vulkan", hardware{ram: 31 * gib / 2, vram: 12 * gib}, "big", reasonGPU},
		{"RTX de 8 GB", "vulkan", hardware{ram: 32 * gib, vram: 8 * gib}, "light", reasonSmallGPU},
		{"GPU grande y poca RAM", "vulkan", hardware{ram: 8 * gib, vram: 16 * gib}, "light", reasonLowRAM},
		{"GPU grande y RAM sin leer", "vulkan", hardware{vram: 16 * gib}, "light", reasonLowRAM},
		{"GPU de 24 GB con la build de CPU", "cpu", hardware{ram: 64 * gib, vram: 24 * gib}, "light", reasonCPUBuild},
		{"sin build", "", hardware{ram: 64 * gib, vram: 24 * gib}, "light", reasonCPUBuild},
		{"Apple de 16 GB", "metal", hardware{ram: 16 * gib}, "light", reasonLowUnified},
		{"Apple de 32 GB", "metal", hardware{ram: 32 * gib}, "big", reasonUnified},
		{"nada leído", "vulkan", hardware{}, "light", reasonNoGPU},
	} {
		got := recommend("light", "big", tc.accel, tc.hw)
		if got.Model != tc.model || got.Reason != tc.reason {
			t.Errorf("%s: %+v", tc.name, got)
		}
	}
}

func TestHardwareReadersIgnoreWhatTheyCannotTrust(t *testing.T) {
	// dos GPU de 8 GB no son una de 16
	if got := maxOf(parseMiB("8192\r\n8192\r\n")); got != 8*gib {
		t.Errorf("nvidia-smi: %d", got)
	}
	for _, bad := range []string{"", "[N/A]\n", "-5\n", "99999999999999999\n", "Unable to determine"} {
		if got := maxOf(parseMiB(bad)); got != 0 {
			t.Errorf("%q: %d", bad, got)
		}
	}
	if got := memTotal("MemFree: 1 kB\nMemTotal:       32768000 kB\n"); got != 32768000<<10 {
		t.Errorf("meminfo: %d", got)
	}
	if memTotal("nada") != 0 {
		t.Error("sin MemTotal no se sabe")
	}
	root := t.TempDir()
	writeText(t, filepath.Join(root, "card0", "device", "mem_info_vram_total"), "17163091968\n")
	writeText(t, filepath.Join(root, "card1", "device", "mem_info_vram_total"), "basura")
	if got := amdVRAM(root); !slices.Equal(got, []int64{17163091968}) {
		t.Errorf("AMD: %v", got)
	}
}
