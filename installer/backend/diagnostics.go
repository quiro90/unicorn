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
	return out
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
