package main

import (
	"errors"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"strings"
)

// UninstallKeep es lo que la persona marcó para conservar al desinstalar. Lo demás se borra;
// binarios, PATH, accesos directos, skills y hooks se quitan siempre. Los restos de versiones
// anteriores (legacy.go) quedan salvo que marque CleanLegacy.
type UninstallKeep struct {
	Stats       bool `json:"stats"`
	Memory      bool `json:"memory"`
	Models      bool `json:"models"`
	Config      bool `json:"config"`
	CleanLegacy bool `json:"cleanLegacy"`
}

// Grupos de <home> (ver dataGroup); always es lo que se borra siempre.
const (
	groupStats  = "stats"
	groupMemory = "memory"
	groupModels = "models"
	groupConfig = "config"
	groupLegacy = "legacy"
	groupAlways = "always"
)

// anyData dice si se conserva algo de <home>.
func (keep UninstallKeep) anyData(home string) bool {
	return keep.Stats || keep.Memory || keep.Models || keep.Config || (!keep.CleanLegacy && hasLegacyFiles(home))
}

// keeps dice si el grupo de <home> se conserva.
func (keep UninstallKeep) keeps(group string) bool {
	switch group {
	case groupStats:
		return keep.Stats
	case groupMemory:
		return keep.Memory
	case groupModels:
		return keep.Models
	case groupConfig:
		return keep.Config
	case groupLegacy:
		return !keep.CleanLegacy
	}
	return false
}

// UninstallPreview es lo que se borra al desinstalar, para mostrarlo antes de confirmar.
type UninstallPreview struct {
	// Items son skills, hooks y accesos directos (registro más escaneo de todos los perfiles).
	Items []installation `json:"items"`
	// Path es la carpeta que sale del PATH ("" si no estaba).
	Path string `json:"path"`
	// LegacyTask dice si quedó la tarea programada de una versión anterior.
	LegacyTask bool `json:"legacyTask"`
	// Home es <home> y Data, lo que tiene adentro por grupo (stats, memory, models, config,
	// legacy y always) con su tamaño: la ventana ofrece conservar los cuatro primeros y borrar
	// los restos de versiones anteriores.
	Home string      `json:"home"`
	Data []DataGroup `json:"data"`
	// Running es la exploración de la memoria de archivos en curso, que se termina antes.
	Running []int `json:"running"`
}

// DataGroup es una parte de <home> (ver dataGroup) y lo que pesa.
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
	preview := UninstallPreview{Items: items, Home: env.home, LegacyTask: env.schedule.installed(), Running: runningMemory(env)}
	if env.path.Contains(binDir(env.home)) {
		preview.Path = binDir(env.home)
	}
	if dirExists(env.home) {
		preview.Data = homeData(env.home)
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
			if file := skillPath(root); fileExists(file) {
				add(client.Name, kindSkill, file)
			}
		}
		for _, path := range env.userHookFiles(client, all) {
			if data, err := os.ReadFile(path); err == nil && containsHooks(data, *client.hook) {
				add(client.Name, kindHook, path)
			}
		}
	}
	return items, nil
}

// homeData agrupa lo que hay en <home> por lo que la persona puede conservar (sin grupos vacíos).
// Cuenta por presencia de archivos, no solo por tamaño: un archivo de 0 bytes también cuenta.
func homeData(home string) []DataGroup {
	order := []string{groupMemory, groupConfig, groupModels, groupStats, groupLegacy, groupAlways}
	sizes := map[string]int64{}
	seen := map[string]bool{}
	walkHomeFiles(home, func(path, rel string, info fs.FileInfo) {
		group := dataGroup(rel)
		sizes[group] += info.Size()
		seen[group] = true
	})
	var out []DataGroup
	for _, name := range order {
		if seen[name] {
			out = append(out, DataGroup{Name: name, Bytes: sizes[name]})
		}
	}
	return out
}

// walkHomeFiles recorre los archivos de <home> con su ruta relativa en formato /.
func walkHomeFiles(home string, visit func(path, rel string, info fs.FileInfo)) {
	filepath.WalkDir(home, func(path string, entry fs.DirEntry, err error) error {
		if err != nil || entry.IsDir() {
			return nil
		}
		info, err := entry.Info()
		if err != nil {
			return nil
		}
		rel, _ := filepath.Rel(home, path)
		visit(path, filepath.ToSlash(rel), info)
		return nil
	})
}

// dataGroup clasifica una ruta relativa a <home> (ver estado.md). Conservar es explícito: lo
// que no se reconoce (binarios, registro, cachés, registros de diagnóstico) se borra siempre.
func dataGroup(rel string) string {
	switch {
	case isLegacy(rel):
		return groupLegacy
	case rel == "stats.json", rel == "stats.lock":
		return groupStats
	case rel == "unicorn.toml":
		return groupConfig
	case strings.HasPrefix(rel, "memory/"):
		return groupMemory
	case strings.HasPrefix(rel, "models/"):
		return groupModels
	}
	return groupAlways
}

// runningMemory es el PID de la exploración en curso, según el CLI.
func runningMemory(env environment) []int {
	var status struct {
		Running *uint32 `json:"running"`
	}
	if cliJSON(env, &status, "memory", "status") != nil || status.Running == nil {
		return nil
	}
	return []int{int(*status.Running)}
}

// stopProcesses termina lo que corre de unicorn: una exploración abierta bloquea el borrado de
// <home> en Windows.
func stopProcesses(env environment, ui UI) {
	for _, pid := range runningMemory(env) {
		if err := env.cli.kill(pid); err != nil {
			ui.Warn(fmt.Sprintf(ui.Lang().text("no se pudo terminar el proceso %d: %v", "could not stop process %d: %v"), pid, err))
		}
	}
	env.stopEngine(env.home)
}

// uninstall quita lo que unicorn instaló salvo lo que keep conserva (la ventana ya mostró la
// vista previa y pidió confirmación). Si algo no se puede quitar, sigue con lo demás e informa
// qué quedó.
func uninstall(env environment, keep UninstallKeep, ui UI) error {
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
		// lo de <home> va al final, según keep
		if err := removeIntegration(item, env, ui); err != nil {
			fail(err)
			continue
		}
		ui.Info(fmt.Sprintf(text("Quitado: %s", "Removed: %s"), item.File))
	}
	if _, _, err := env.path.Remove(binDir(env.home)); err != nil {
		fail(fmt.Errorf(text("no se pudo quitar %s del PATH: %w", "could not remove %s from the PATH: %w"), binDir(env.home), err))
	}
	if keep.CleanLegacy {
		fail(env.schedule.remove())
	}
	stopProcesses(env, ui)
	leftLegacy := !keep.CleanLegacy && hasLegacyFiles(env.home)
	if err := removeHome(env, keep); err != nil {
		fail(fmt.Errorf(text("no se pudo borrar %s: %w (cierra los clientes que usan unicorn y vuelve a desinstalar)",
			"could not delete %s: %w (close the clients that use unicorn and uninstall again)"), env.home, err))
	}

	if len(failed) > 0 {
		return errors.New(text("quedaron cosas sin desinstalar", "some things were left installed"))
	}
	if kept := keptNames(keep, leftLegacy, ui.Lang()); len(kept) > 0 {
		ui.Info(fmt.Sprintf(text("Unicorn se desinstaló. Se conservó: %s.", "Unicorn was uninstalled. Kept: %s."),
			strings.Join(kept, ", ")))
		return nil
	}
	ui.Info(text("Unicorn se desinstaló por completo.", "Unicorn was fully uninstalled."))
	return nil
}

// keptNames son los grupos que quedaron en <home>, para el mensaje final.
func keptNames(keep UninstallKeep, leftLegacy bool, lang language) []string {
	var out []string
	for _, k := range []struct {
		on     bool
		es, en string
	}{
		{keep.Stats, "métricas", "metrics"}, {keep.Memory, "relación de archivos", "file relations"},
		{keep.Models, "modelos", "models"}, {keep.Config, "configuración", "configuration"},
		{leftLegacy, "restos de versiones anteriores", "leftovers from earlier versions"},
	} {
		if k.on {
			out = append(out, lang.text(k.es, k.en))
		}
	}
	return out
}

// removeIntegration quita una skill, los hooks de unicorn de un archivo o un acceso directo.
func removeIntegration(item installation, env environment, ui UI) error {
	lang := ui.Lang()
	switch item.Kind {
	case kindSkill:
		return removeSkill(item.File, lang)
	case kindHook:
		return removeHookEntries(item, env, ui)
	case kindShortcut:
		return removeShortcutFile(item.File, lang)
	}
	return nil
}

// removeSkill borra la carpeta unicorn/ de la skill, sin tocar las demás skills.
func removeSkill(file string, lang language) error {
	dir := filepath.Dir(file)
	if filepath.Base(file) != skillFileName || filepath.Base(dir) != skillFolder {
		return fmt.Errorf(lang.text("no se borra %s: no es la skill de unicorn", "%s is not deleted: it is not the unicorn skill"), file)
	}
	return os.RemoveAll(dir)
}

// removeHome borra <home> salvo lo que keep conserva. Sin nada que conservar borra la carpeta
// entera; si no, cada archivo de un grupo no conservado y las carpetas que quedan vacías, con
// bin/ al final. Si el Manager que corre está adentro, en Windows no puede borrarse a sí mismo:
// deja programado el borrado de la carpeta (<home> o bin/) para cuando termine.
func removeHome(env environment, keep UninstallKeep) error {
	if !keep.anyData(env.home) {
		return removeOrSchedule(env, env.home)
	}
	bin := binDir(env.home)
	var errs []error
	walkHomeFiles(env.home, func(path, rel string, _ fs.FileInfo) {
		if !insideDir(path, bin) && !keep.keeps(dataGroup(rel)) {
			errs = append(errs, removeIfExists(path))
		}
	})
	removeEmptyDirs(env.home, bin)
	errs = append(errs, removeOrSchedule(env, bin))
	return errors.Join(errs...)
}

// removeOrSchedule borra dir; si falla porque el Manager que corre está adentro, programa el
// borrado para cuando termine.
func removeOrSchedule(env environment, dir string) error {
	err := os.RemoveAll(dir)
	if err == nil {
		return nil
	}
	if env.self != "" && insideDir(env.self, dir) {
		return removeAfterExit(dir)
	}
	return err
}

// removeEmptyDirs borra las carpetas vacías dentro de home (de la más honda a la menos), salvo
// skip, que se borra aparte.
func removeEmptyDirs(home, skip string) {
	var dirs []string
	filepath.WalkDir(home, func(path string, entry fs.DirEntry, err error) error {
		if err == nil && entry.IsDir() && path != home && path != skip {
			dirs = append(dirs, path)
		}
		if err == nil && path == skip {
			return filepath.SkipDir
		}
		return nil
	})
	for i := len(dirs) - 1; i >= 0; i-- {
		os.Remove(dirs[i]) // falla si no está vacía: queda
	}
}
