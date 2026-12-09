package main

import (
	"errors"
	"fmt"
	"path/filepath"
	"slices"
)

// Result es lo que la ventana muestra al terminar una operación que instala: lo que falta hacer
// en cada agente y los archivos de configuración que se recrearon con los predeterminados (solo
// al reemplazar desde otro ejecutable).
type Result struct {
	Next  []NextStep `json:"next"`
	Reset []string   `json:"reset"`
}

// NextStep es algo que la persona tiene que hacer en un agente: una nota del cliente (aprobar
// los hooks, reiniciar) o un hook que no se pudo fusionar y va a mano (File y Snippet).
type NextStep struct {
	Client  string `json:"client"`
	Kind    string `json:"kind"` // "note" o "manual"
	Text    string `json:"text"`
	File    string `json:"file"`
	Snippet string `json:"snippet"`
}

// install es la instalación completa: la primera vez, al retomar una que se cortó y al reaplicar.
// Las claves van primero (lo único escrito a mano, que no se recupera del equipo) y los modelos al
// final (sin ellos unicorn ya busca con el ranking léxico, y la descarga es lo que más falla).
func install(plan Plan, env environment, ui UI) ([]NextStep, error) {
	text := ui.Lang().text
	if err := refuseDowngrade(env, ui.Lang()); err != nil {
		return nil, err
	}
	if err := ensureLayout(env.home); err != nil {
		return nil, err
	}
	if plan.Modify {
		ui.Info(text("Actualizando la instalación existente.", "Updating the existing installation."))
	}
	if err := installKeys(plan, ui); err != nil {
		return nil, err
	}
	if err := installPrograms(env, ui); err != nil {
		return nil, err
	}
	if err := installBase(plan.Lang, env, ui); err != nil {
		return nil, err
	}
	if err := writeApis(plan, env, ui); err != nil {
		return nil, err
	}
	next, err := installIntegrations(plan, env, ui)
	if err != nil {
		return next, err
	}
	return next, finishInstall(env, ui)
}

// update reemplaza los binarios con los de este Manager (otro ejecutable que el instalado) y
// vuelve a aplicar lo que ya estaba: agentes y perfiles salen del registro; claves y apis.toml
// quedan como están. Los archivos de configuración que el CLI nuevo ya no acepta se restablecen.
func update(env environment, ui UI) (Result, error) {
	var result Result
	if !currentState(env).Foreign {
		return result, errors.New(ui.Lang().text("abrí el nuevo archivo del Manager", "open the new Manager file"))
	}
	if err := refuseDowngrade(env, ui.Lang()); err != nil {
		return result, err
	}
	if err := ensureLayout(env.home); err != nil {
		return result, err
	}
	if err := installPrograms(env, ui); err != nil {
		return result, err
	}
	var err error
	if result.Reset, err = resetIncompatible(env, ui); err != nil {
		return result, err
	}
	plan, err := newPlan(appliedRequest(currentState(env)), env, ui.Lang())
	if err != nil {
		return result, err
	}
	if err := installBase(plan.Lang, env, ui); err != nil {
		return result, err
	}
	if result.Next, err = installIntegrations(plan, env, ui); err != nil {
		return result, err
	}
	return result, finishInstall(env, ui)
}

// appliedRequest es lo instalado, como si la ventana lo pidiera de nuevo: sin claves nuevas y sin
// nada que quitar.
func appliedRequest(state State) ApplyRequest {
	req := ApplyRequest{Language: state.Language, Profiles: map[string][]string{}}
	for _, c := range state.Clients {
		if c.Selected {
			req.Clients = append(req.Clients, c.Name)
		}
		if c.Profiles != nil {
			req.Profiles[c.Name] = selectedPaths(c.Profiles)
		}
	}
	for _, p := range state.Providers {
		if p.Configured {
			req.Providers = append(req.Providers, ProviderRequest{Name: p.Name, Model: p.Model, URL: p.URL})
		}
	}
	return req
}

// applySelection aplica lo elegido en el administrador (claves, apis.toml, skills y hooks) sin
// tocar binarios, PATH, acceso directo ni modelos: un cambio de agente o de clave no depende de
// la red ni de que unicorn esté en uso.
func applySelection(plan Plan, env environment, ui UI) ([]NextStep, error) {
	if err := installKeys(plan, ui); err != nil {
		return nil, err
	}
	if err := writeApis(plan, env, ui); err != nil {
		return nil, err
	}
	return installIntegrations(plan, env, ui)
}

// refuseDowngrade frena un reemplazo con una versión más vieja antes de tocar nada. Una versión
// ilegible no bloquea: reinstalar repara un CLI roto o ausente.
func refuseDowngrade(env environment, lang language) error {
	if !fileExists(unicornBin(env.home)) || !isForeign(env) {
		return nil
	}
	installed := versionNumber(env.version(unicornBin(env.home)))
	if installed != "" && compareVersions(version, installed) < 0 {
		return fmt.Errorf(lang.text("no se puede reemplazar la versión instalada (%s) con %s", "cannot replace the installed version (%s) with %s"), installed, version)
	}
	return nil
}

// installPrograms copia unicorn y el Manager a <home>/bin, con el daemon detenido (en Windows un
// binario en uso no se puede pisar).
func installPrograms(env environment, ui UI) error {
	text := ui.Lang().text
	env.stopEngine(env.home)
	binPath, err := installBinary(env.home, env.payload, ui.Lang())
	if err != nil {
		return err
	}
	ui.Info(fmt.Sprintf(text("Binario instalado en %s", "Binary installed at %s"), binPath))
	_, err = copySelf(env.home, env.self, ui.Lang())
	return err
}

// installBase escribe el idioma en unicorn.toml, el PATH y el acceso directo.
func installBase(lang language, env environment, ui UI) error {
	text := ui.Lang().text
	configFile, err := writeUnicornConfig(env.home, lang)
	if err != nil {
		return err
	}
	ui.Info(fmt.Sprintf(text("Configuración escrita en %s", "Configuration written to %s"), configFile))

	// el PATH y el acceso directo no son opcionales: los usan los hooks (unicorn por nombre) y
	// es la única forma de abrir el Manager instalado, el único que se usa
	if err := addToUserPath(env, ui); err != nil {
		return err
	}
	return createShortcut(env, filepath.Join(binDir(env.home), managerName()), ui)
}

// installIntegrations escribe, por cliente, la skill y el hook; al final quita los registrados
// que no se volvieron a escribir (lo desmarcado). Las claves y apis.toml van aparte: al
// reemplazar desde otro ejecutable quedan como están.
func installIntegrations(plan Plan, env environment, ui UI) ([]NextStep, error) {
	skills, err := installSkills(plan, env, ui)
	if err != nil {
		return nil, err
	}
	hooked, next, err := installHooks(plan, unicornBin(env.home), env, ui)
	if err != nil {
		return next, err
	}
	return next, pruneDeselected(plan, append(skills, hooked...), env, ui)
}

// finishInstall deja los modelos Blink verificados y anota la instalación como completa.
func finishInstall(env environment, ui UI) error {
	if err := env.models(env.home, ui); err != nil {
		return err
	}
	return markComplete(env)
}

// pruneDeselected quita la skill y los hooks registrados que esta instalación no volvió a
// escribir (los de los clientes o perfiles que se desmarcaron) y olvida a los clientes que no
// están en el plan: una carpeta compartida sigue si otro cliente elegido la usa.
func pruneDeselected(plan Plan, kept []string, env environment, ui UI) error {
	text := ui.Lang().text
	entries, err := readRegistry(env.home)
	if err != nil {
		return err
	}
	for _, entry := range entries {
		if slices.Contains(kept, entry.File) {
			continue
		}
		kept = append(kept, entry.File) // otra entrada del mismo archivo no lo vuelve a quitar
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
	return forgetClientsExcept(env, plan.Clients)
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
