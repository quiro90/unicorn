package main

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"strings"
)

// Hooks: antes de cada comando de terminal el cliente le pregunta a `unicorn hook pre-tool`,
// que devuelve el comando con `unicorn` delante (y cambia la búsqueda web nativa por `unicorn
// web`); después de un comando que corrió tal cual, `unicorn hook post-tool` achica su salida si
// es grande (solo los clientes que permiten reemplazarla); al iniciar la sesión, `unicorn hook
// session-start` le da la guía de uso. Todos los clientes reciben además la skill. Formatos
// confirmados en la documentación oficial (paso 00 de unicorn-hooks, unicorn-web y
// salida-post-ejecucion).

// hookEvent es una entrada a registrar: el evento del cliente, su matcher (vacío: todos), el
// evento de `unicorn hook` y, si las hay, las condiciones `if` (una regla de permisos por
// handler; el cliente lanza el hook solo si alguna coincide).
type hookEvent struct {
	name, matcher, arg string
	when               []string
}

// hookSpec describe dónde y cómo registra hooks un cliente. El archivo es uno de tres: uno
// por perfil elegido (profileFile), uno de aplicación (appConfig) o uno de usuario (userFile).
type hookSpec struct {
	agent       string // --agent de `unicorn hook`
	profileFile string // dentro de cada perfil elegido (Claude Code, Codex)
	appConfig   string // relativo a %APPDATA% o ~/.config (Devin)
	userFile    string // relativo al home del usuario
	root        []string
	events      []hookEvent
	file        hookFile
}

// hookFile es qué clase de archivo lleva el hook del cliente.
type hookFile int

const (
	// mergedJSON: los grupos de unicorn se fusionan en el JSON del cliente; lo demás queda igual.
	mergedJSON hookFile = iota
	// ownJSON: el archivo es solo de unicorn (Copilot CLI lee cada `hooks/*.json`). Se escribe
	// entero, con `version`, y sus entradas son los handlers mismos (sin grupo).
	ownJSON
	// tsExtension: la extensión TypeScript de Pi (pi.go). Se escribe entera y se reconoce por su
	// primera línea; events queda vacío.
	tsExtension
)

// ownsFile dice si el archivo es solo de unicorn: desinstalar lo borra en vez de editarlo.
func (spec hookSpec) ownsFile() bool { return spec.file != mergedJSON }

func preTool(name, matcher string) hookEvent {
	return hookEvent{name: name, matcher: matcher, arg: "pre-tool"}
}

func postTool(name, matcher string) hookEvent {
	return hookEvent{name: name, matcher: matcher, arg: "post-tool"}
}

var sessionStart = hookEvent{name: "SessionStart", arg: "session-start"}

// opaqueReads son las condiciones del hook de `Read` de Claude Code: solo los documentos y los
// comprimidos, que `Read` no sabe abrir. Con `if`, el resto de las lecturas no lanza el hook
// (cuesta ~85 ms por llamada en Windows).
var opaqueReads = func() hookEvent {
	exts := []string{"docx", "xlsx", "pptx", "odt", "ods", "odp", "zip", "7z", "tar", "tgz", "tar.gz"}
	when := make([]string, len(exts))
	for i, ext := range exts {
		when[i] = "Read(*." + ext + ")"
	}
	return hookEvent{name: "PreToolUse", matcher: "Read", arg: "pre-tool", when: when}
}()

// hooksRoot es la ruta del objeto de hooks dentro del archivo, igual en todos los clientes.
var hooksRoot = []string{"hooks"}

// hookTarget es un archivo de hooks y la ruta del objeto de hooks dentro de él.
type hookTarget struct {
	path string
	root []string
}

// userHookFiles son los archivos de hooks de usuario del cliente (uno por perfil elegido si
// los tiene); nil si el cliente no recibe hook.
func (env environment) userHookFiles(client Client, chosen profiles) []hookTarget {
	spec := client.hook
	switch {
	case spec == nil:
		return nil
	case spec.profileFile != "":
		dirs := chosen.of(client.profile)
		targets := make([]hookTarget, len(dirs))
		for i, dir := range dirs {
			targets[i] = hookTarget{filepath.Join(dir, spec.profileFile), spec.root}
		}
		return targets
	case spec.appConfig != "":
		return []hookTarget{{env.appConfigPath(spec.appConfig), spec.root}}
	}
	return []hookTarget{{env.userPath(client, spec.userFile), spec.root}}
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

// hookGroup es el elemento del arreglo del evento: matcher y el comando (uno por condición
// `if`, si las hay).
func hookGroup(binPath string, spec hookSpec, event hookEvent) jsonObject {
	if spec.file == ownJSON {
		// Copilot CLI: `command` vale para bash y PowerShell; `matcher` filtra por herramienta
		handler := jsonObject{{"type", "command"}}
		if event.matcher != "" {
			handler = append(handler, jsonField{"matcher", event.matcher})
		}
		return append(handler, jsonField{"command", hookCommand(binPath, spec, event)})
	}
	var group jsonObject
	if event.matcher != "" {
		group = append(group, jsonField{"matcher", event.matcher})
	}
	command := hookCommand(binPath, spec, event)
	handlers := []any{jsonObject{{"type", "command"}, {"command", command}}}
	if len(event.when) > 0 {
		handlers = handlers[:0]
		for _, when := range event.when {
			handlers = append(handlers, jsonObject{{"type", "command"}, {"if", when}, {"command", command}})
		}
	}
	return append(group, jsonField{"hooks", handlers})
}

// isUnicornGroup reconoce un elemento escrito por el instalador: un comando `… hook …` de unicorn.
func isUnicornGroup(raw []byte) bool {
	type handler struct {
		Command string `json:"command"`
	}
	var group struct {
		handler
		Hooks []handler `json:"hooks"`
	}
	if json.Unmarshal(raw, &group) != nil {
		return false
	}
	// un grupo con sus handlers, o un handler suelto (Copilot CLI)
	for _, hook := range append(group.Hooks, group.handler) {
		if strings.Contains(hook.Command, "unicorn") && strings.Contains(hook.Command, " hook ") {
			return true
		}
	}
	return false
}

// mergeHooks devuelve data con los grupos de unicorn de cada evento: quita los anteriores y
// agrega los nuevos (un evento puede tener varios, como el `PreToolUse` de Claude Code).
func mergeHooks(data []byte, root []string, binPath string, spec hookSpec) ([]byte, error) {
	switch spec.file {
	case tsExtension:
		return mergePiExtension(data, binPath)
	case ownJSON:
		return ownHooksFile(root, binPath, spec)
	}
	var err error
	if data, err = removeHooks(data, root, spec); err != nil {
		return nil, err
	}
	never := func([]byte) bool { return false }
	for _, event := range spec.events {
		keys := append(append([]string{}, root...), event.name)
		if data, err = upsertElement(data, keys, hookGroup(binPath, spec, event), never); err != nil {
			return nil, err
		}
	}
	return data, nil
}

// ownHooksFile es el archivo entero de un cliente con archivo propio: `version` y los hooks de
// unicorn bajo root.
func ownHooksFile(root []string, binPath string, spec hookSpec) ([]byte, error) {
	events := jsonObject{}
	for _, event := range spec.events {
		events = append(events, jsonField{event.name, []any{hookGroup(binPath, spec, event)}})
	}
	var doc any = events
	for i := len(root) - 1; i >= 0; i-- {
		doc = jsonObject{{root[i], doc}}
	}
	doc = append(jsonObject{{"version", 1}}, doc.(jsonObject)...)
	data, err := encodeJSON(doc, "", "  ")
	if err != nil {
		return nil, err
	}
	return append(data, '\n'), nil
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
	if spec.file == tsExtension {
		return isPiExtension(data)
	}
	for _, event := range spec.events {
		for _, element := range elementsAt(data, append(append([]string{}, root...), event.name)) {
			if isUnicornGroup(element) {
				return true
			}
		}
	}
	return false
}

// installHooks registra los hooks de cada cliente del plan que los soporta. Devuelve los
// archivos que quedaron con ellos y lo que la persona tiene que hacer: la nota del cliente si su
// hook se escribió ahora, o el bloque para agregar a mano si el archivo no se pudo fusionar.
func installHooks(plan Plan, binPath string, env environment, ui UI) ([]string, []NextStep, error) {
	text := ui.Lang().text
	var errs []error
	var installed []string
	var next []NextStep
	hooked := false
	for _, client := range plan.Clients {
		if !hasHook(client) {
			continue
		}
		spec := *client.hook
		// la extensión de Pi lanza el binario sin shell: la ruta con espacios le sirve
		hooked = hooked || spec.file != tsExtension
		wrote := false
		for _, target := range env.userHookFiles(client, plan.profiles()) {
			changed, err := editConfigFile(target.path, ui.Lang(), func(current []byte) ([]byte, error) {
				return mergeHooks(current, target.root, binPath, spec)
			})
			switch {
			case errors.Is(err, errUnmergeable):
				snippet, _ := mergeHooks(nil, target.root, binPath, spec)
				ui.Warn(fmt.Sprintf(text("%s: no se modificó %s (%v); el bloque para agregar a mano está en Próximos pasos.",
					"%s: %s was not modified (%v); the block to add by hand is in Next steps."), client.Name, target.path, err))
				next = append(next, NextStep{Client: client.Name, Kind: "manual", File: target.path, Snippet: string(snippet),
					Text: manualHint(spec, ui.Lang())})
				continue
			case err != nil:
				errs = append(errs, fmt.Errorf("%s: %w", client.Name, err))
				continue
			case changed:
				wrote = true
				ui.Info(fmt.Sprintf(text("%s: hook instalado en %s", "%s: hook installed in %s"), client.Name, target.path))
			default:
				ui.Info(fmt.Sprintf(text("%s: el hook ya estaba en %s", "%s: hook already in %s"), client.Name, target.path))
			}
			installed = append(installed, target.path)
			if err := recordInstallation(env, client.Name, kindHook, target.path); err != nil {
				return installed, next, err
			}
		}
		if note := client.hookNote(ui.Lang()); note != "" && wrote {
			next = append(next, NextStep{Client: client.Name, Kind: "note", Text: note})
		}
	}
	if hooked && strings.ContainsAny(binPath, " \t") && !onPath(env) {
		ui.Warn(text("Los hooks llaman a `unicorn` del PATH (la ruta tiene espacios) y no está en el PATH: agrégalo o los hooks no harán nada.",
			"The hooks call `unicorn` from the PATH (the path has spaces) and it is not on the PATH: add it or the hooks will do nothing."))
	}
	return installed, next, errors.Join(errs...)
}

// manualHint es qué hacer con un archivo de hooks que no se tocó.
func manualHint(spec hookSpec, lang language) string {
	if spec.file == tsExtension {
		return lang.text("Ya hay un unicorn.ts que no escribió Unicorn y no se tocó: renombrá el tuyo y volvé a aplicar, o guardá esta extensión con otro nombre en la misma carpeta.",
			"There is already a unicorn.ts that Unicorn did not write and it was left alone: rename yours and apply again, or save this extension under another name in the same folder.")
	}
	return lang.text("Agregá estos hooks a mano: el archivo tiene comentarios o una forma inesperada y no se tocó.",
		"Add these hooks by hand: the file has comments or an unexpected shape and was left alone.")
}

// removeHookEntries quita solo los hooks de unicorn del archivo, con respaldo.
func removeHookEntries(item installation, lang language) error {
	client, ok := lookupClient(item.Client)
	if !ok || !hasHook(client) {
		return nil
	}
	spec := *client.hook
	if spec.ownsFile() {
		if err := os.Remove(item.File); err != nil && !errors.Is(err, fs.ErrNotExist) {
			return fmt.Errorf(lang.text("no se pudo borrar %s: %w (bórralo a mano)",
				"could not delete %s: %w (delete it by hand)"), item.File, err)
		}
		return nil
	}
	_, err := editConfigFile(item.File, lang, func(current []byte) ([]byte, error) {
		return removeHooks(current, spec.root, spec)
	})
	if err != nil {
		return fmt.Errorf(lang.text("no se pudieron quitar los hooks de unicorn de %s: %w (quítalos a mano)",
			"could not remove the unicorn hooks from %s: %w (remove them by hand)"), item.File, err)
	}
	return nil
}

// editConfigFile reescribe path (un JSON o la extensión de Pi) con el resultado de edit, con
// respaldo del archivo previo. Devuelve false si el archivo quedó igual.
func editConfigFile(path string, lang language, edit func(current []byte) ([]byte, error)) (changed bool, err error) {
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
			return false, fmt.Errorf(lang.text("no se pudo crear el respaldo: %w", "could not create the backup: %w"), err)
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
