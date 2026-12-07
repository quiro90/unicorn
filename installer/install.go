package main

import (
	"fmt"
	"slices"
)

// install ejecuta el plan: binario, copia del manager, unicorn.toml, PATH, acceso directo,
// modelos Blink, claves, apis.toml y, por cliente, la skill (installSkills) y el hook (installHooks). Al
// final quita la skill y los hooks registrados que no se volvieron a escribir (lo desmarcado).
func install(plan Plan, env environment, ui UI) error {
	text := ui.Lang().text
	if err := ensureLayout(env.home); err != nil {
		return err
	}
	if plan.Modify {
		ui.Info(text("Actualizando la instalación existente.", "Updating the existing installation."))
	}

	env.stopEngine(env.home)
	binPath, err := installBinary(env.home, env.payload, plan.Lang)
	if err != nil {
		return err
	}
	ui.Info(fmt.Sprintf(text("Binario instalado en %s", "Binary installed at %s"), binPath))
	manager, err := copySelf(env.home, env.self, plan.Lang)
	if err != nil {
		return err
	}

	configFile, err := writeUnicornConfig(env.home, plan.Lang)
	if err != nil {
		return err
	}
	ui.Info(fmt.Sprintf(text("Configuración escrita en %s", "Configuration written to %s"), configFile))

	// el PATH y el acceso directo no son opcionales: los usan los hooks (unicorn por nombre) y
	// es la única forma de abrir el Manager instalado, el único que se usa
	if err := addToUserPath(env, ui); err != nil {
		return err
	}
	if err := createShortcut(env, manager, ui); err != nil {
		return err
	}
	if err := env.models(env.home, ui); err != nil {
		return err
	}
	if err := installKeys(plan, env, ui); err != nil {
		return err
	}
	if err := writeApis(plan, env, ui); err != nil {
		return err
	}
	skills, err := installSkills(plan, env, ui)
	if err != nil {
		return err
	}
	hooked, err := installHooks(plan, binPath, env, ui)
	if err != nil {
		return err
	}
	return pruneDeselected(append(skills, hooked...), env, ui)
}

// pruneDeselected quita la skill y los hooks registrados que esta instalación no volvió a
// escribir: los de los clientes o perfiles que se desmarcaron.
func pruneDeselected(kept []string, env environment, ui UI) error {
	text := ui.Lang().text
	entries, err := readRegistry(env.home)
	if err != nil {
		return err
	}
	for _, entry := range entries {
		if slices.Contains(kept, entry.File) {
			continue
		}
		switch entry.Kind {
		case kindSkill:
			err = removeSkill(entry.File, ui.Lang())
		case kindHook:
			err = removeHookEntries(entry, ui.Lang())
		default:
			continue
		}
		if err != nil {
			return err
		}
		ui.Info(fmt.Sprintf(text("%s: quitado de %s", "%s: removed from %s"), entry.Client, entry.File))
	}
	return nil
}

// addToUserPath agrega <home>/bin al PATH del usuario y lo avisa.
func addToUserPath(env environment, ui UI) error {
	text := ui.Lang().text
	location, changed, err := env.path.Add(binDir(env.home))
	if err != nil {
		return fmt.Errorf(text("no se pudo agregar %s al PATH: %w", "could not add %s to the PATH: %w"), binDir(env.home), err)
	}
	if changed {
		ui.Warn(fmt.Sprintf(text("Se agregó %s al PATH de usuario (%s). Abre una terminal nueva para usarlo.", "Added %s to the user PATH (%s). Open a new terminal to use it."), binDir(env.home), location))
	} else {
		ui.Info(fmt.Sprintf(text("%s ya estaba en el PATH (%s).", "%s was already on the PATH (%s)."), binDir(env.home), location))
	}
	return nil
}
