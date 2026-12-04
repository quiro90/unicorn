package main

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"runtime"
	"strings"
)

// Hooks: antes de cada comando de terminal el cliente le pregunta a `unicorn hook pre-tool`,
// que devuelve el comando con `unicorn` delante (y cambia la búsqueda web nativa por `unicorn
// web`); al iniciar la sesión, `unicorn hook session-start` le da la guía de uso. Todos los
// clientes reciben además la skill. Formatos confirmados en la documentación oficial (paso 00
// de unicorn-hooks y de unicorn-web).

// hookEvent es una entrada a registrar: el evento del cliente, su matcher (vacío: todos) y el
// evento de `unicorn hook`.
type hookEvent struct{ name, matcher, arg string }

// hookSpec describe dónde y cómo registra hooks un cliente.
type hookSpec struct {
	agent    string // --agent de `unicorn hook`
	userFile string // relativo al home del usuario (Claude Code y Codex van por perfil y Devin aparte: sin userFile)
	root     []string
	events   []hookEvent
}

func preTool(name, matcher string) hookEvent { return hookEvent{name, matcher, "pre-tool"} }

var sessionStart = hookEvent{"SessionStart", "", "session-start"}

var hooks = []string{"hooks"}

// hookSpecs es la tabla por nombre de cliente; los ausentes reciben la skill.
var hookSpecs = map[string]hookSpec{
	claudeCodeName: {agent: "claude", root: hooks,
		events: []hookEvent{preTool("PreToolUse", "Bash|PowerShell|Grep|Glob|WebSearch|WebFetch|Edit|Write|MultiEdit|NotebookEdit"), sessionStart}},
	codexName: {agent: "codex", root: hooks,
		events: []hookEvent{preTool("PreToolUse", "Bash"), sessionStart}},
	"Qwen Code": {agent: "qwen", userFile: ".qwen/settings.json", root: hooks,
		events: []hookEvent{preTool("PreToolUse", "run_shell_command"), sessionStart}},
	"Qoder CLI": {agent: "qoder", userFile: ".qoder/settings.json", root: hooks,
		events: []hookEvent{preTool("PreToolUse", "Bash"), sessionStart}},
	"Devin Local": {agent: "devin", root: hooks,
		events: []hookEvent{preTool("PreToolUse", "exec"), sessionStart}},
	"Gemini CLI": {agent: "gemini", userFile: ".gemini/settings.json", root: hooks,
		events: []hookEvent{preTool("BeforeTool", "run_shell_command|google_web_search|web_fetch"), sessionStart}},
}

// hasHook dice si el cliente recibe hook (además de la skill).
func hasHook(client Client) bool {
	_, ok := hookSpecs[client.Name]
	return ok
}

// hookTarget es un archivo de hooks y la ruta del objeto de hooks dentro de él.
type hookTarget struct {
	path string
	root []string
}

// userHookFiles son los archivos de hooks de usuario del cliente, uno por perfil elegido.
func (env environment) userHookFiles(client Client, spec hookSpec, chosen profiles) []hookTarget {
	perProfile := func(dirs []string, file string) []hookTarget {
		targets := make([]hookTarget, len(dirs))
		for i, dir := range dirs {
			targets[i] = hookTarget{filepath.Join(dir, file), spec.root}
		}
		return targets
	}
	switch client.Name {
	case claudeCodeName:
		return perProfile(chosen.claude, "settings.json")
	case codexName:
		return perProfile(chosen.codex, "hooks.json")
	case "Devin Local":
		return []hookTarget{{env.devinConfig(), spec.root}}
	}
	return []hookTarget{{env.userPath(client, spec.userFile), spec.root}}
}

// devinConfig es la configuración de usuario de Devin (%APPDATA%\devin\config.json en Windows).
func (env environment) devinConfig() string {
	if appData := env.getenv("APPDATA"); runtime.GOOS == "windows" && appData != "" {
		return filepath.Join(appData, "devin", "config.json")
	}
	return filepath.Join(env.userHome, ".config", "devin", "config.json")
}

// hookCommand es la línea que corre el cliente. Sin espacios en la ruta, la del binario;
// con espacios, `unicorn` del PATH: una ruta entre comillas no la entienden igual bash y
// PowerShell. Si el comando falla, el cliente sigue con su comando original.
func hookCommand(binPath string, spec hookSpec, event hookEvent) string {
	program := filepath.ToSlash(binPath)
	if strings.ContainsAny(program, " \t") {
		program = "unicorn"
	}
	return fmt.Sprintf("%s hook %s --agent %s", program, event.arg, spec.agent)
}

// hookGroup es el elemento del arreglo del evento: matcher y el comando.
func hookGroup(binPath string, spec hookSpec, event hookEvent) jsonObject {
	var group jsonObject
	if event.matcher != "" {
		group = append(group, jsonField{"matcher", event.matcher})
	}
	command := jsonObject{{"type", "command"}, {"command", hookCommand(binPath, spec, event)}}
	return append(group, jsonField{"hooks", []any{command}})
}

// isUnicornGroup reconoce un elemento escrito por el instalador: un comando `… hook …` de unicorn.
func isUnicornGroup(raw []byte) bool {
	var group struct {
		Hooks []struct {
			Command string `json:"command"`
		} `json:"hooks"`
	}
	if json.Unmarshal(raw, &group) != nil {
		return false
	}
	for _, hook := range group.Hooks {
		if strings.Contains(hook.Command, "unicorn") && strings.Contains(hook.Command, " hook ") {
			return true
		}
	}
	return false
}

// mergeHooks devuelve data con un grupo de unicorn por evento (reemplaza el anterior).
func mergeHooks(data []byte, root []string, binPath string, spec hookSpec) ([]byte, error) {
	var err error
	for _, event := range spec.events {
		keys := append(append([]string{}, root...), event.name)
		if data, err = upsertElement(data, keys, hookGroup(binPath, spec, event), isUnicornGroup); err != nil {
			return nil, err
		}
	}
	return data, nil
}

// removeHooks devuelve data sin los grupos de unicorn; el resto queda igual.
func removeHooks(data []byte, root []string, spec hookSpec) ([]byte, error) {
	var err error
	for _, event := range spec.events {
		keys := append(append([]string{}, root...), event.name)
		if data, err = removeElements(data, keys, isUnicornGroup); err != nil {
			return nil, err
		}
	}
	return data, nil
}

// containsHooks dice si data tiene algún grupo de unicorn.
func containsHooks(data []byte, root []string, spec hookSpec) bool {
	for _, event := range spec.events {
		for _, element := range elementsAt(data, append(append([]string{}, root...), event.name)) {
			if isUnicornGroup(element) {
				return true
			}
		}
	}
	return false
}

// installHooks registra los hooks de cada cliente del plan que los soporta y devuelve los
// archivos que quedaron con ellos.
func installHooks(plan Plan, binPath string, env environment, ui UI) ([]string, error) {
	text := ui.Lang().text
	var errs []error
	var installed []string
	any := false
	for _, client := range plan.Clients {
		spec, ok := hookSpecs[client.Name]
		if !ok {
			continue
		}
		any = true
		for _, target := range env.userHookFiles(client, spec, plan.profiles()) {
			changed, err := editJSONFile(target.path, func(current []byte) ([]byte, error) {
				return mergeHooks(current, target.root, binPath, spec)
			})
			switch {
			case errors.Is(err, errUnmergeable):
				snippet, _ := mergeHooks(nil, target.root, binPath, spec)
				ui.Warn(fmt.Sprintf(text(
					"%s: no se modificó %s (%v). Agregá estos hooks a mano:\n%s",
					"%s: %s was not modified (%v). Add these hooks by hand:\n%s"),
					client.Name, target.path, err, snippet))
				continue
			case err != nil:
				errs = append(errs, fmt.Errorf("%s: %w", client.Name, err))
				continue
			case changed:
				ui.Info(fmt.Sprintf(text("%s: hook instalado en %s", "%s: hook installed in %s"), client.Name, target.path))
			default:
				ui.Info(fmt.Sprintf(text("%s: el hook ya estaba en %s", "%s: hook already in %s"), client.Name, target.path))
			}
			installed = append(installed, target.path)
			if err := recordInstallation(env, client.Name, kindHook, target.path); err != nil {
				return installed, err
			}
		}
		if note := hookNote(client.Name, text); note != "" {
			ui.Warn(note)
		}
	}
	if any && strings.ContainsAny(binPath, " \t") && !onPath(env) {
		ui.Warn(text("Los hooks llaman a `unicorn` del PATH (la ruta tiene espacios) y no está en el PATH: agrégalo o los hooks no harán nada.",
			"The hooks call `unicorn` from the PATH (the path has spaces) and it is not on the PATH: add it or the hooks will do nothing."))
	}
	return installed, errors.Join(errs...)
}

// hookNote es lo que la persona tiene que hacer en el cliente para que el hook corra.
func hookNote(client string, text func(es, en string) string) string {
	switch client {
	case codexName:
		return text("Codex: aprueba el hook una vez con /hooks.", "Codex: approve the hook once with /hooks.")
	case "Qoder CLI":
		return text("Qoder: reinicia el IDE para que lea los hooks.", "Qoder: restart the IDE so it loads the hooks.")
	}
	return ""
}

// removeHookEntries quita solo los hooks de unicorn del archivo, con respaldo.
func removeHookEntries(item installation) error {
	spec, ok := hookSpecs[item.Client]
	if !ok {
		return nil
	}
	_, err := editJSONFile(item.File, func(current []byte) ([]byte, error) {
		return removeHooks(current, spec.root, spec)
	})
	if err != nil {
		return fmt.Errorf("no se pudieron quitar los hooks de unicorn de %s: %w (quítalos a mano)", item.File, err)
	}
	return nil
}

// editJSONFile reescribe path con el resultado de edit, con respaldo del
// archivo previo. Devuelve false si el archivo quedó igual.
func editJSONFile(path string, edit func(current []byte) ([]byte, error)) (changed bool, err error) {
	current, err := os.ReadFile(path)
	exists := err == nil
	if err != nil && !errors.Is(err, fs.ErrNotExist) {
		return false, err
	}
	edited, err := edit(current)
	if err != nil {
		return false, err
	}
	if exists && bytes.Equal(edited, current) {
		return false, nil
	}

	perm := os.FileMode(0o644)
	if exists {
		info, err := os.Stat(path)
		if err != nil {
			return false, err
		}
		perm = info.Mode().Perm()
		if err := os.WriteFile(path+".bak-unicorn", current, perm); err != nil {
			return false, fmt.Errorf("no se pudo crear el respaldo: %w", err)
		}
	}
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		return false, err
	}
	err = writeAtomic(path, perm, func(file *os.File) error {
		_, err := file.Write(edited)
		return err
	})
	return err == nil, err
}
