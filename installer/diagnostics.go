package main

import (
	"context"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"time"
)

// Diagnostics es el estado de la instalación, solo lectura: lo que la ventana muestra en
// Modelos y en Configuración › Diagnóstico.
type Diagnostics struct {
	// Version es lo que responde `unicorn --version` ("" si no está o no responde).
	Version  string     `json:"version"`
	Binary   PathStatus `json:"binary"`
	Manager  PathStatus `json:"manager"`
	Config   PathStatus `json:"config"`
	Stats    PathStatus `json:"stats"`
	OnPath   bool       `json:"onPath"`
	Shortcut PathStatus `json:"shortcut"`
	Desktop  PathStatus `json:"desktop"`
	// Shortcuts dice cuáles se eligieron: uno no elegido que falta no es un problema.
	Shortcuts Shortcuts   `json:"shortcuts"`
	Models    []ModelInfo `json:"models"`
}

type PathStatus struct {
	Path   string `json:"path"`
	Exists bool   `json:"exists"`
}

// ModelInfo es un modelo del catálogo: Bytes es su tamaño según el catálogo y Present, si
// están todos sus archivos con ese tamaño (el sha256 lo comprueba VerifyModels).
type ModelInfo struct {
	Name    string `json:"name"`
	Dir     string `json:"dir"`
	License string `json:"license"`
	Bytes   int64  `json:"bytes"`
	Present bool   `json:"present"`
	// Sessions marca el modelo de la memoria de sesiones (Gemma): se muestra junto a los Blink,
	// pero su descarga y su sha256 son de sessions.go, no de VerifyModels.
	Sessions bool `json:"sessions"`
}

func status(path string) PathStatus {
	_, err := os.Stat(path)
	return PathStatus{Path: path, Exists: err == nil}
}

func diagnose(env environment) Diagnostics {
	bin := unicornBin(env.home)
	out := Diagnostics{
		Binary:    status(bin),
		Manager:   status(filepath.Join(binDir(env.home), managerName())),
		Config:    status(unicornConfigPath(env.home)),
		Stats:     status(statsPath(env.home)),
		OnPath:    onPath(env),
		Shortcut:  status(shortcutFile(env)),
		Desktop:   status(desktopShortcutFile(env)),
		Shortcuts: shortcutChoice(env),
		Models:    []ModelInfo{},
	}
	if out.Binary.Exists {
		out.Version = env.version(bin)
	}
	catalog, err := loadCatalog()
	if err != nil {
		return out
	}
	for _, m := range catalog {
		info := ModelInfo{Name: m.Name, Dir: m.dir(env.home), License: m.License, Bytes: m.bytes(), Present: true}
		for _, file := range m.Files {
			stat, err := os.Stat(filepath.Join(m.dir(env.home), file.Name))
			if err != nil || stat.Size() != file.Size {
				info.Present = false
			}
		}
		out.Models = append(out.Models, info)
	}
	if info, ok := sessionsModel(env.home, env.llama.catalog.Model); ok {
		out.Models = append(out.Models, info)
	}
	return out
}

// sessionsModel es el GGUF de `[sessions] model`, si está en disco. Si es el del catálogo
// (catalog), lleva su nombre y licencia; uno elegido a mano, solo el nombre del archivo.
func sessionsModel(home string, catalog model) (ModelInfo, bool) {
	path := readSessionsConfig(home).model
	if path == "" {
		return ModelInfo{}, false
	}
	stat, err := os.Stat(path)
	if err != nil || stat.IsDir() {
		return ModelInfo{}, false
	}
	name, license := filepath.Base(path), ""
	if filepath.Dir(path) == catalog.dir(home) {
		name, license = catalog.Name, catalog.License
	}
	return ModelInfo{Name: name, Dir: filepath.Dir(path), License: license, Bytes: stat.Size(), Present: true, Sessions: true}, true
}

// unicornVersion corre `unicorn --version` con un tope corto: un binario colgado no debe
// trabar la ventana.
func unicornVersion(bin string) string {
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	cmd := exec.CommandContext(ctx, bin, "--version")
	hideWindow(cmd)
	data, err := cmd.Output()
	if err != nil {
		return ""
	}
	return strings.TrimSpace(string(data))
}
