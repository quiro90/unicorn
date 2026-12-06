package main

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"strings"
)

// Instalados: qué `llama-server` hay y cuál usa la memoria de sesiones, bajar otra build del
// catálogo, borrar una propia y borrar el modelo. Lo que no bajó Unicorn nunca se borra, y
// borrar lo que está en uso desactiva la memoria de sesiones (lo guardado queda).

// LlamaInventory es lo que muestra Instalados › Programas.
type LlamaInventory struct {
	Servers []LlamaServer `json:"servers"`
	// InUse es la ruta de [sessions] server ("" si no hay).
	InUse  string             `json:"in_use"`
	Builds []LlamaBuildOption `json:"builds"`
}

// LlamaBuildOption es una build del catálogo para este sistema.
type LlamaBuildOption struct {
	Tag         string `json:"tag"`
	Name        string `json:"name"`
	Accel       string `json:"accel"`
	Size        int64  `json:"size"`
	Recommended bool   `json:"recommended"`
	Installed   bool   `json:"installed"`
}

// LlamaList junta los `llama-server` encontrados, el que está en uso y las builds del catálogo.
func (s *ManagerService) LlamaList() (LlamaInventory, error) {
	catalog := s.env.llama.catalog
	inv := LlamaInventory{
		Servers: findServers(s.env.home, s.env.llama, s.env.getenv, catalog.Build),
		InUse:   readSessionsConfig(s.env.home).server,
	}
	recommended, _ := catalog.pick(s.env.llama)
	for _, b := range catalog.buildsFor(s.env.llama) {
		inv.Builds = append(inv.Builds, LlamaBuildOption{Tag: catalog.Tag, Name: b.Name, Accel: b.Accel, Size: b.Size,
			Recommended: b.Name == recommended.Name,
			Installed:   fileExists(filepath.Join(llamaDir(s.env.home), b.Accel, serverName(b.OS)))})
	}
	return inv, nil
}

// LlamaDownload baja (o reemplaza) la build del catálogo con esa aceleración.
func (s *ManagerService) LlamaDownload(accel string) error {
	catalog := s.env.llama.catalog
	var build *llamaBuild
	for _, b := range catalog.buildsFor(s.env.llama) {
		if b.Accel == accel {
			build = &b
			break
		}
	}
	if build == nil {
		return fmt.Errorf("there is no %q llama.cpp build for this system", accel)
	}
	return s.run(initialLanguage(s.env), func(ui UI) error {
		path, err := installBuild(s.env.home, *build, catalog.Tag, s.env.llama, ui)
		if err == nil {
			ui.Info(fmt.Sprintf(ui.Lang().text("Instalado en %s", "Installed at %s"), path))
		}
		return err
	})
}

// LlamaRemove borra una build propia (<home>/llama/<accel> entera). Si es la que usa la
// memoria de sesiones, primero la desactiva y olvida el servidor.
func (s *ManagerService) LlamaRemove(path string) error {
	dir, ok := ownBuildDir(s.env.home, path)
	if !ok {
		return fmt.Errorf("%s was not installed by Unicorn: it is not removed", path)
	}
	if inUse := readSessionsConfig(s.env.home).server; inUse != "" && insideDir(inUse, dir) {
		if err := s.forgetSessionsKey("server"); err != nil {
			return err
		}
	}
	return os.RemoveAll(dir)
}

// SessionsRemoveModel desactiva la memoria de sesiones y borra el modelo; las notas quedan.
func (s *ManagerService) SessionsRemoveModel() error {
	if err := s.forgetSessionsKey("model"); err != nil {
		return err
	}
	return os.RemoveAll(s.env.llama.catalog.Model.dir(s.env.home))
}

// forgetSessionsKey desactiva la memoria y quita server o model de [sessions]: así no queda
// apuntando a algo borrado a propósito (eso se mostraría como un faltante).
func (s *ManagerService) forgetSessionsKey(key string) error {
	err := writeSessions(s.env.home, func(t map[string]any) {
		t["enabled"] = false
		delete(t, key)
	})
	return errors.Join(err, s.env.schedule.remove())
}

// serverInfo describe el `llama-server` en uso, con el origen si está entre los encontrados.
func (s *ManagerService) serverInfo(path string) LlamaServer {
	build := s.env.llama.catalog.Build
	for _, f := range findServers(s.env.home, s.env.llama, s.env.getenv, build) {
		if samePath(f.Path, path, s.env.llama.goos == "windows") {
			return f
		}
	}
	return describeServer(s.env.home, s.env.llama, path, originCustom, build)
}

// ownBuildDir es <home>/llama/<accel> si path es un archivo dentro de esa carpeta.
func ownBuildDir(home, path string) (string, bool) {
	abs, err := filepath.Abs(path)
	if err != nil || !insideDir(abs, llamaDir(home)) {
		return "", false
	}
	rel, err := filepath.Rel(llamaDir(home), abs)
	if err != nil {
		return "", false
	}
	first, rest, nested := strings.Cut(filepath.ToSlash(rel), "/")
	if !nested || rest == "" || first == "" || first == ".." {
		return "", false
	}
	return filepath.Join(llamaDir(home), first), true
}
