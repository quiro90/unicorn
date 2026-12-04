package main

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"strings"
)

// detection es lo que el instalador encuentra instalado: lo del registro más
// un escaneo de las ubicaciones globales conocidas.
type detection struct {
	items []installation
	bin   string // <home>/bin si existe
}

func (found detection) any() bool { return len(found.items) > 0 || found.bin != "" }

// detect une el registro con el escaneo de las skills y los archivos de hooks de usuario de
// cada cliente (con todos los perfiles de Claude Code y Codex) y las claves del almacén.
func detect(env environment) (detection, error) {
	items, err := readRegistry(env.home)
	if err != nil {
		return detection{}, err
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
		spec, ok := hookSpecs[client.Name]
		if !ok {
			continue
		}
		for _, target := range env.userHookFiles(client, spec, all) {
			if data, err := os.ReadFile(target.path); err == nil && containsHooks(data, target.root, spec) {
				add(client.Name, kindHook, target.path)
			}
		}
	}
	for _, p := range providers {
		if keyStored(p.keyID) {
			add("", kindKey, p.keyID)
		}
	}

	found := detection{items: items}
	if info, err := os.Stat(binDir(env.home)); err == nil && info.IsDir() {
		found.bin = binDir(env.home)
	}
	return found, nil
}

// describe lista todo lo que se va a borrar.
func (found detection) describe(env environment, text func(es, en string) string) string {
	var out strings.Builder
	fmt.Fprintln(&out, text("Se va a desinstalar:", "This will be uninstalled:"))
	for _, item := range found.items {
		switch item.Kind {
		case kindSkill:
			fmt.Fprintf(&out, text("  skill de %s: %s\n", "  %s skill: %s\n"), item.Client, filepath.Dir(item.File))
		case kindHook:
			fmt.Fprintf(&out, text("  hooks de %s: %s\n", "  %s hooks: %s\n"), item.Client, item.File)
		case kindKey:
			fmt.Fprintf(&out, text("  clave %s del almacén seguro\n", "  key %s from the secure store\n"), item.File)
		}
	}
	fmt.Fprintf(&out, text("  %s del PATH de usuario\n", "  %s from the user PATH\n"), binDir(env.home))
	fmt.Fprintf(&out, "  %s", env.home)
	return out.String()
}

// uninstall quita todo lo que unicorn instaló, tras mostrar la lista y pedir
// confirmación (salvo con --yes). Si algo no se puede quitar, sigue con lo
// demás e informa qué quedó.
func uninstall(env environment, ui UI, yes bool) error {
	text := ui.Lang().text
	found, err := detect(env)
	if err != nil {
		return err
	}
	if !found.any() {
		ui.Info(text("No hay nada de unicorn para desinstalar.", "There is nothing from unicorn to uninstall."))
		return nil
	}
	ui.Warn(found.describe(env, text))
	if !yes {
		confirmed, err := ui.Confirm(text("¿Desinstalar todo esto?", "Uninstall all of this?"), false)
		if err != nil {
			return err
		}
		if !confirmed {
			return errors.New(text("desinstalación cancelada", "uninstall cancelled"))
		}
	}

	var failed []error
	fail := func(err error) {
		if err != nil {
			ui.Warn(err.Error())
			failed = append(failed, err)
		}
	}
	for _, item := range found.items {
		switch item.Kind { // unicorn.toml, los modelos y el índice se borran con <home>
		case kindSkill:
			fail(removeSkill(item.File))
		case kindHook:
			fail(removeHookEntries(item))
		case kindKey:
			fail(deleteKey(item.File))
		}
	}
	if _, _, err := env.path.Remove(binDir(env.home)); err != nil {
		fail(fmt.Errorf("no se pudo quitar %s del PATH: %w", binDir(env.home), err))
	}
	env.stopEngine(env.home)
	if err := removeHome(env); err != nil {
		fail(fmt.Errorf("no se pudo borrar %s: %w (cierra los clientes que usan unicorn y vuelve a ejecutar --uninstall)", env.home, err))
	}

	if len(failed) > 0 {
		return fmt.Errorf("%s", text("quedaron cosas sin desinstalar", "some things were left installed"))
	}
	ui.Info(text("Unicorn se desinstaló por completo.", "Unicorn was fully uninstalled."))
	return nil
}

// removeSkill borra la carpeta unicorn/ de la skill, sin tocar las demás skills.
func removeSkill(file string) error {
	dir := filepath.Dir(file)
	if filepath.Base(file) != "SKILL.md" || filepath.Base(dir) != skillFolder {
		return fmt.Errorf("no se borra %s: no es la skill de unicorn", file)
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
	if rel, relErr := filepath.Rel(env.home, env.self); env.self != "" && relErr == nil && !strings.HasPrefix(rel, "..") {
		return removeAfterExit(env.home)
	}
	return err
}
