package main

import (
	"encoding/json"
	"errors"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"strings"
)

// UninstallPreview es lo que se borra al desinstalar, para mostrarlo antes de confirmar.
type UninstallPreview struct {
	// Items son skills, hooks y accesos directos (registro más escaneo de todos los perfiles).
	Items []installation `json:"items"`
	// Keys son los ids que hay en el almacén; KeysError, por qué no se pudo leer (igual se
	// intentan borrar todas).
	Keys      []string `json:"keys"`
	KeysError string   `json:"keysError"`
	// Path es la carpeta que sale del PATH ("" si no estaba); Schedule, si hay tarea programada.
	Path     string `json:"path"`
	Schedule bool   `json:"schedule"`
	// Home es <home> y Data, lo que tiene adentro, agrupado y con su tamaño.
	Home string      `json:"home"`
	Data []DataGroup `json:"data"`
	// Running son los procesos de unicorn (exploración, corrida de sesiones) que se terminan antes.
	Running []int `json:"running"`
}

// DataGroup es una parte de <home>: sessions (notas), relations (memoria de archivos), blink,
// gemma, llama (los llama-server propios) u other (binarios, configuración, cachés).
type DataGroup struct {
	Name  string `json:"name"`
	Bytes int64  `json:"bytes"`
}

// previewUninstall junta lo que uninstall va a quitar.
func previewUninstall(env environment) (UninstallPreview, error) {
	items, err := detect(env)
	if err != nil {
		return UninstallPreview{}, err
	}
	preview := UninstallPreview{Items: items, Home: env.home, Schedule: env.schedule.installed(), Running: runningMemory(env)}
	stored, err := storedProviders()
	if err != nil {
		preview.KeysError = err.Error()
	}
	for _, p := range providers {
		if stored[p.name] {
			preview.Keys = append(preview.Keys, p.keyID)
		}
	}
	if env.path.Contains(binDir(env.home)) {
		preview.Path = binDir(env.home)
	}
	if dirExists(env.home) {
		gemma := ""
		if model := env.llama.catalog.Model; model.Name != "" {
			gemma = model.dir(env.home)
		}
		preview.Data = homeData(env.home, gemma)
	}
	return preview, nil
}

// detect une el registro con el escaneo de las skills y los archivos de hooks de usuario de
// cada cliente en todos sus perfiles.
func detect(env environment) ([]installation, error) {
	items, err := readRegistry(env.home)
	if err != nil {
		return nil, err
	}
	known := map[string]bool{}
	for _, item := range items {
		known[item.File] = true
	}
	add := func(client, kind, file string) {
		if !known[file] {
			known[file] = true
			items = append(items, installation{Client: client, Kind: kind, File: file})
		}
	}
	all := env.allProfiles()
	for _, client := range clients {
		for _, root := range env.userSkillRoots(client, all) {
			if file := filepath.Join(root, skillFolder, "SKILL.md"); fileExists(file) {
				add(client.Name, kindSkill, file)
			}
		}
		for _, target := range env.userHookFiles(client, all) {
			if data, err := os.ReadFile(target.path); err == nil && containsHooks(data, target.root, *client.hook) {
				add(client.Name, kindHook, target.path)
			}
		}
	}
	return items, nil
}

// homeData agrupa lo que hay en <home> por lo que la persona pierde (sin grupos vacíos). gemma
// es la carpeta del modelo de la memoria de sesiones.
func homeData(home, gemma string) []DataGroup {
	order := []string{"sessions", "relations", "blink", "gemma", "llama", "other"}
	sizes := map[string]int64{}
	filepath.WalkDir(home, func(path string, entry fs.DirEntry, err error) error {
		if err != nil || entry.IsDir() {
			return nil
		}
		info, err := entry.Info()
		if err != nil {
			return nil
		}
		group := "gemma"
		if gemma == "" || !insideDir(path, gemma) {
			rel, _ := filepath.Rel(home, path)
			group = dataGroup(filepath.ToSlash(rel))
		}
		sizes[group] += info.Size()
		return nil
	})
	var out []DataGroup
	for _, name := range order {
		if sizes[name] > 0 {
			out = append(out, DataGroup{Name: name, Bytes: sizes[name]})
		}
	}
	return out
}

// dataGroup clasifica una ruta relativa a <home> (ver estado.md).
func dataGroup(rel string) string {
	switch {
	case strings.HasPrefix(rel, "memory/sessions"), strings.HasPrefix(rel, "memory/calibrate/"):
		return "sessions"
	case strings.HasPrefix(rel, "memory/"):
		return "relations"
	case strings.HasPrefix(rel, "models/"):
		return "blink"
	case strings.HasPrefix(rel, "llama/"):
		return "llama"
	}
	return "other"
}

// runningMemory son los PID de la exploración y de la corrida de sesiones en curso, según el CLI.
func runningMemory(env environment) []int {
	var out []int
	for _, command := range []string{"status", "sessions-status"} {
		var status struct {
			Running *uint32 `json:"running"`
		}
		data, err := env.memory.run(env.home, "memory", command)
		if err == nil && json.Unmarshal(data, &status) == nil && status.Running != nil {
			out = append(out, int(*status.Running))
		}
	}
	return out
}

// uninstall quita todo lo que unicorn instaló (la ventana ya mostró la vista previa y pidió
// confirmación). Si algo no se puede quitar, sigue con lo demás e informa qué quedó.
func uninstall(env environment, ui UI) error {
	text := ui.Lang().text
	items, err := detect(env)
	if err != nil {
		return err
	}
	if len(items) == 0 && !dirExists(env.home) {
		ui.Info(text("No hay nada de unicorn para desinstalar.", "There is nothing from unicorn to uninstall."))
		return nil
	}

	var failed []error
	fail := func(err error) {
		if err != nil {
			ui.Warn(err.Error())
			failed = append(failed, err)
		}
	}
	for _, item := range items {
		switch item.Kind { // unicorn.toml, los modelos y las memorias se borran con <home>
		case kindSkill:
			fail(removeSkill(item.File, ui.Lang()))
		case kindHook:
			fail(removeHookEntries(item, ui.Lang()))
		case kindShortcut:
			fail(removeShortcutFile(item.File, ui.Lang()))
		}
		ui.Info(fmt.Sprintf(text("Quitado: %s", "Removed: %s"), item.File))
	}
	// todas, aunque el almacén no se haya podido leer: borrar una que no está no es un error
	for _, p := range providers {
		fail(deleteKey(p.keyID, ui.Lang()))
	}
	if _, _, err := env.path.Remove(binDir(env.home)); err != nil {
		fail(fmt.Errorf(text("no se pudo quitar %s del PATH: %w", "could not remove %s from the PATH: %w"), binDir(env.home), err))
	}
	fail(env.schedule.remove())
	// una exploración o una corrida de sesiones abiertas bloquean el borrado de <home> en Windows
	for _, pid := range runningMemory(env) {
		if err := env.memory.kill(pid); err != nil {
			ui.Warn(fmt.Sprintf(text("no se pudo terminar el proceso %d: %v", "could not stop process %d: %v"), pid, err))
		}
	}
	env.stopEngine(env.home)
	if err := removeHome(env); err != nil {
		fail(fmt.Errorf(text("no se pudo borrar %s: %w (cierra los clientes que usan unicorn y vuelve a desinstalar)",
			"could not delete %s: %w (close the clients that use unicorn and uninstall again)"), env.home, err))
	}

	if len(failed) > 0 {
		return errors.New(text("quedaron cosas sin desinstalar", "some things were left installed"))
	}
	ui.Info(text("Unicorn se desinstaló por completo.", "Unicorn was fully uninstalled."))
	return nil
}

// removeSkill borra la carpeta unicorn/ de la skill, sin tocar las demás skills.
func removeSkill(file string, lang language) error {
	dir := filepath.Dir(file)
	if filepath.Base(file) != "SKILL.md" || filepath.Base(dir) != skillFolder {
		return fmt.Errorf(lang.text("no se borra %s: no es la skill de unicorn", "%s is not deleted: it is not the unicorn skill"), file)
	}
	return os.RemoveAll(dir)
}

// removeHome borra <home>. Si el instalador que corre es la copia de <home>/bin, en Windows no
// puede borrarse a sí mismo: borra el resto y deja programado el borrado de la carpeta para
// cuando termine.
func removeHome(env environment) error {
	err := os.RemoveAll(env.home)
	if err == nil {
		return nil
	}
	if env.self != "" && insideDir(env.self, env.home) {
		return removeAfterExit(env.home)
	}
	return err
}
