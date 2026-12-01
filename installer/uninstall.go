package main

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"strings"
)

// detection es lo que el instalador encuentra instalado: lo del registro más
// un escaneo de las ubicaciones globales conocidas.
type detection struct {
	items []installation
	bin   string // <home>/bin si existe
}

func (found detection) any() bool { return len(found.items) > 0 || found.bin != "" }

// counts cuenta los archivos globales (de usuario) y los de proyectos.
func (found detection) counts() (global, project int) {
	for _, item := range found.items {
		if item.Scope == scopeUser {
			global++
		} else {
			project++
		}
	}
	return global, project
}

// projects son las raíces de los proyectos con una instalación, sin repetir.
func (found detection) projects() []string {
	var roots []string
	for _, item := range found.items {
		// solo raíces absolutas: un registro dañado nunca borra .unicorn/ relativo al cwd
		if item.Scope == scopeProject && filepath.IsAbs(item.Root) && !slices.Contains(roots, item.Root) {
			roots = append(roots, item.Root)
		}
	}
	return roots
}

// detect une el registro con el escaneo de las skills y los archivos MCP de
// usuario de cada cliente (con todos los perfiles de Claude Code).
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
			items = append(items, installation{Scope: scopeUser, Root: env.userHome, Client: client, Kind: kind, File: file})
		}
	}

	profiles := env.claudeProfiles()
	for _, client := range clients {
		for _, root := range env.userSkillRoots(client, profiles) {
			if file := filepath.Join(root, skillFolder, "SKILL.md"); fileExists(file) {
				add(client.Name, kindSkill, file)
			}
		}
		spec, ok := mcpSpecs[client.Name]
		if !ok {
			continue
		}
		for _, file := range env.userMCPFiles(client, spec, profiles) {
			if data, err := os.ReadFile(file); err == nil && spec.contains(data) {
				add(client.Name, kindMCP, file)
			}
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
		case kindMCP:
			fmt.Fprintf(&out, text("  entrada MCP de %s: %s\n", "  %s MCP entry: %s\n"), item.Client, item.File)
		case kindKey:
			fmt.Fprintf(&out, text("  key %s del almacén seguro\n", "  key %s from the secure store\n"), item.File)
		case kindAgents:
			fmt.Fprintf(&out, text("  bloque de unicorn en %s\n", "  unicorn block in %s\n"), item.File)
		default:
			fmt.Fprintf(&out, text("  fuentes: %s\n", "  sources: %s\n"), item.File)
		}
	}
	for _, root := range found.projects() {
		fmt.Fprintf(&out, text("  índice del proyecto: %s\n", "  project index: %s\n"), filepath.Join(root, ".unicorn"))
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
		switch item.Kind { // sources.toml se borra con <home>
		case kindSkill:
			fail(removeSkill(item.File))
		case kindMCP:
			fail(removeMCPEntry(item))
		case kindAgents:
			fail(removeAgentsBlock(item.File))
		case kindKey:
			fail(deleteKey(item.File))
		}
	}
	for _, root := range found.projects() {
		fail(os.RemoveAll(filepath.Join(root, ".unicorn")))
	}
	if _, _, err := env.path.Remove(binDir(env.home)); err != nil {
		fail(fmt.Errorf("no se pudo quitar %s del PATH: %w", binDir(env.home), err))
	}
	if err := os.RemoveAll(env.home); err != nil {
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

// removeMCPEntry quita solo la entrada unicorn del archivo MCP, con respaldo.
func removeMCPEntry(item installation) error {
	spec, ok := mcpSpecs[item.Client]
	if !ok {
		return nil
	}
	_, err := editMCPFile(item.File, spec.remove)
	if err != nil {
		return fmt.Errorf("no se pudo quitar la entrada unicorn de %s: %w (quítala a mano)", item.File, err)
	}
	return nil
}
