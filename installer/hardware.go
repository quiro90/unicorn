package main

import (
	"context"
	"os"
	"os/exec"
	"path/filepath"
	"strconv"
	"strings"
	"sync"
	"time"
)

// Qué modelo local conviene en este equipo. Lo decide la memoria dedicada de la GPU: la que informa
// `llama-server --list-devices` cuenta la RAM compartida de una GPU integrada (una Iris Xe figura con
// 20 GB) y recomendaría un modelo que ahí no anda bien. Un dato que falta, no se lee o no cierra no
// se adivina: queda el modelo liviano.

const (
	gib = int64(1) << 30
	// Lo que tiene que haber para el modelo grande. Los equipos informan un poco menos que lo nominal
	// (una GPU de 12 GB, 11,9; 16 GB de RAM, 15,5): el corte deja pasar esa diferencia.
	bigModelVRAM    = 23 * gib / 2
	bigModelRAM     = 15 * gib
	bigModelUnified = 24 * gib

	hardwareTimeout = 3 * time.Second
)

// hardware es lo que importa del equipo para elegir el modelo; 0 es «no se sabe».
type hardware struct {
	ram int64
	// vram es la memoria dedicada de la GPU que más tiene: la de varias no se suma.
	vram int64
}

// Motivos de la recomendación; los textos los pone la ventana.
const (
	reasonNoGPU      = "no_gpu"     // no se detectó una GPU con memoria dedicada
	reasonCPUBuild   = "cpu"        // la build de este equipo no usa la GPU
	reasonSmallGPU   = "small_gpu"  // GPU con poca memoria
	reasonLowRAM     = "low_ram"    // la GPU alcanza, la RAM no (o no se sabe)
	reasonGPU        = "gpu"        // GPU con memoria de sobra
	reasonUnified    = "unified"    // Apple Silicon con memoria de sobra
	reasonLowUnified = "low_memory" // Apple Silicon con poca memoria
)

// Recommendation es el modelo que conviene, por qué y los GB que lo explican (0 si no hay dato).
type Recommendation struct {
	Model  string `json:"model"`
	Reason string `json:"reason"`
	GB     int64  `json:"gb"`
}

// recommend elige entre el modelo liviano y el grande del catálogo; accel es la aceleración de la
// build de este equipo.
func recommend(light, big, accel string, hw hardware) Recommendation {
	rounded := func(bytes int64) int64 { return (bytes + gib/2) / gib }
	switch {
	case accel == "metal" && hw.ram >= bigModelUnified:
		return Recommendation{big, reasonUnified, rounded(hw.ram)}
	case accel == "metal":
		return Recommendation{light, reasonLowUnified, rounded(hw.ram)}
	case accel != "vulkan":
		return Recommendation{light, reasonCPUBuild, 0}
	case hw.vram <= 0:
		return Recommendation{light, reasonNoGPU, 0}
	case hw.vram < bigModelVRAM:
		return Recommendation{light, reasonSmallGPU, rounded(hw.vram)}
	case hw.ram < bigModelRAM:
		return Recommendation{light, reasonLowRAM, rounded(hw.ram)}
	}
	return Recommendation{big, reasonGPU, rounded(hw.vram)}
}

// detectHardware lee el equipo una sola vez: no cambia mientras corre el Manager.
var detectHardware = sync.OnceValue(func() hardware {
	hw := hardware{ram: totalRAM(), vram: maxOf(adapterVRAM())}
	hw.vram = max(hw.vram, maxOf(parseMiB(commandOutput("nvidia-smi", "--query-gpu=memory.total", "--format=csv,noheader,nounits"))))
	return hw
})

// commandOutput es la salida de un comando corto; "" si no está, falla o tarda.
func commandOutput(name string, args ...string) string {
	ctx, cancel := context.WithTimeout(context.Background(), hardwareTimeout)
	defer cancel()
	cmd := exec.CommandContext(ctx, name, args...)
	hideWindow(cmd)
	out, err := cmd.Output()
	if err != nil {
		return ""
	}
	return string(out)
}

// parseMiB lee la salida de nvidia-smi: los MiB de cada GPU, uno por línea.
func parseMiB(text string) []int64 {
	var out []int64
	for line := range strings.Lines(text) {
		if n, ok := positive(line); ok {
			out = append(out, n<<20)
		}
	}
	return out
}

// amdVRAM son los bytes dedicados que informa el controlador de AMD en Linux.
func amdVRAM(root string) []int64 {
	files, _ := filepath.Glob(filepath.Join(root, "card*", "device", "mem_info_vram_total"))
	var out []int64
	for _, file := range files {
		data, err := os.ReadFile(file)
		if err != nil {
			continue
		}
		if n, ok := positive(string(data)); ok {
			out = append(out, n)
		}
	}
	return out
}

// memTotal lee MemTotal (en kB) de /proc/meminfo.
func memTotal(meminfo string) int64 {
	for line := range strings.Lines(meminfo) {
		if rest, ok := strings.CutPrefix(line, "MemTotal:"); ok {
			n, _ := positive(strings.TrimSuffix(strings.TrimSpace(rest), "kB"))
			return n << 10
		}
	}
	return 0
}

// maxSane descarta un número imposible: ningún equipo tiene 4 TB de memoria de GPU o de RAM acá.
const maxSane = int64(1) << 42

func positive(text string) (int64, bool) {
	n, err := strconv.ParseInt(strings.TrimSpace(text), 10, 64)
	return n, err == nil && n > 0 && n < maxSane
}

func maxOf(values []int64) int64 {
	var out int64
	for _, v := range values {
		if v < maxSane {
			out = max(out, v)
		}
	}
	return out
}
