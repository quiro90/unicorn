package main

import (
	"fmt"
	"path/filepath"
)

// install ejecuta la instalación del plan. Los pasos 02 a 04 se enganchan en
// env.models (installModels), installSkills e installMCP; cada una decide con el plan si
// tiene algo que hacer.
func install(plan Plan, env environment, ui UI) error {
	text := ui.Lang().text
	if err := ensureLayout(env.home); err != nil {
		return err
	}
	announceUpdate(plan, env.home, ui)

	binPath, err := installBinary(env.home, env.payload)
	if err != nil {
		return err
	}
	ui.Info(fmt.Sprintf(text("Binario instalado en %s", "Binary installed at %s"), binPath))

	if err := writeConfig(env.home, plan); err != nil {
		return err
	}
	ui.Info(fmt.Sprintf(text("Configuración escrita en %s", "Configuration written to %s"), configPath(env.home)))

	configFile, err := writeUnicornConfig(env.home, plan)
	if err != nil {
		return err
	}
	// unicorn.toml vive en <home> y se va con él; en el registro figura solo si guarda la key de Brave
	if plan.Brave {
		ui.Info(fmt.Sprintf(text("Key de Brave anotada en %s", "Brave key id written to %s"), configFile))
		if err := recordInstallation(env, plan, "", kindConfig, configFile); err != nil {
			return err
		}
	}

	if plan.NoPath {
		ui.Info(fmt.Sprintf(text("PATH sin cambios (--no-path); agrega %s a mano si lo necesitas.", "PATH unchanged (--no-path); add %s yourself if needed."), binDir(env.home)))
	} else if err := addToUserPath(env, ui); err != nil {
		return err
	}
	if err := env.models(plan, env.home, ui); err != nil {
		return err
	}
	if err := installKeys(plan, env, ui); err != nil {
		return err
	}
	if err := installSkills(plan, env, ui); err != nil {
		return err
	}
	if err := installAgents(plan, env, ui); err != nil {
		return err
	}
	return installMCP(plan, binPath, env, ui)
}

// announceUpdate avisa si ya había una instalación y muestra el cambio de motor.
func announceUpdate(plan Plan, home string, ui UI) {
	if !fileExists(filepath.Join(binDir(home), binaryName())) {
		return
	}
	text := ui.Lang().text
	current := installedEngine(home)
	if current == "" {
		current = engineNone
	}
	ui.Info(fmt.Sprintf(text("Actualizando la instalación existente. Motor actual: %s, nuevo: %s.", "Updating the existing installation. Current engine: %s, new: %s."), current, plan.Engine))
}

// addToUserPath agrega <home>/bin al PATH del usuario y lo avisa.
func addToUserPath(env environment, ui UI) error {
	text := ui.Lang().text
	location, changed, err := env.path.Add(binDir(env.home))
	if err != nil {
		return fmt.Errorf("no se pudo agregar %s al PATH: %w", binDir(env.home), err)
	}
	if changed {
		ui.Warn(fmt.Sprintf(text("Se agregó %s al PATH de usuario (%s). Abre una terminal nueva para usarlo.", "Added %s to the user PATH (%s). Open a new terminal to use it."), binDir(env.home), location))
	} else {
		ui.Info(fmt.Sprintf(text("%s ya estaba en el PATH (%s).", "%s was already on the PATH (%s)."), binDir(env.home), location))
	}
	return nil
}
