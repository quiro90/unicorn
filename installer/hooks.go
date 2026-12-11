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

// hookSpec describe dónde y cómo registra hooks un cliente: por perfil elegido
// (profileFile) o por usuario (userFile).
type hookSpec struct {
	agent       string // --agent de `unicorn hook`
	profileFile string // dentro de cada perfil elegido (Claude Code, Codex)
	userFile    string // relativo a la raíz de usuario del cliente
	events      []hookEvent
	file        hookFile
	// posixShell: el cliente corre sus hooks en bash (Claude Code usa Git Bash en Windows), así
	// que una ruta con espacios puede ir entre comillas.
	posixShell bool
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

// hooksKey es el objeto de hooks dentro del archivo, igual en todos los clientes.
const hooksKey = "hooks"

// eventKeys es la ruta del arreglo de un evento dentro del archivo: hooks.<evento>.
func eventKeys(event hookEvent) []string { return []string{hooksKey, event.name} }

// userHookFiles son los archivos de hooks de usuario del cliente (uno por perfil elegido si
// los tiene); nil si el cliente no recibe hook.
func (env environment) userHookFiles(client Client, chosen chosenProfiles) []string {
	spec := client.hook
	switch {
	case spec == nil:
		return nil
	case spec.profileFile != "":
		dirs := chosen[client.Name]
		paths := make([]string, len(dirs))
		for i, dir := range dirs {
			paths[i] = filepath.Join(dir, spec.profileFile)
		}
		return paths
	}
	return []string{env.userPath(client, spec.userFile)}
}

// hookCommand es la línea que corre el cliente: la ruta del binario, porque una sesión fija su
// PATH al arrancar y la que arrancó antes de instalar no encuentra `unicorn`. Con espacios, entre
// comillas si el cliente corre los hooks en bash; si no, `unicorn` del PATH, porque una ruta
// entre comillas no la entienden igual bash y PowerShell. Si el comando falla, el cliente sigue
// con su comando original.
func hookCommand(binPath string, spec hookSpec, event hookEvent) string {
	program := filepath.ToSlash(binPath)
	if strings.ContainsAny(program, " \t") {
		if spec.posixShell {
			program = `"` + program + `"`
		} else {
			program = "unicorn"
		}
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
func mergeHooks(data []byte, binPath string, spec hookSpec) ([]byte, error) {
	switch spec.file {
	case tsExtension:
		return mergePiExtension(data, binPath)
	case ownJSON:
		return ownHooksFile(binPath, spec)
	}
	var err error
	if data, err = removeHooks(data, spec); err != nil {
		return nil, err
	}
	never := func([]byte) bool { return false }
	for _, event := range spec.events {
		if data, err = upsertElement(data, eventKeys(event), hookGroup(binPath, spec, event), never); err != nil {
			return nil, err
		}
	}
	return data, nil
}

// ownHooksFile es el archivo entero de un cliente con archivo propio: `version` y los hooks de
// unicorn bajo hooks.
func ownHooksFile(binPath string, spec hookSpec) ([]byte, error) {
	events := jsonObject{}
	for _, event := range spec.events {
		events = append(events, jsonField{event.name, []any{hookGroup(binPath, spec, event)}})
	}
	doc := jsonObject{{"version", 1}, {hooksKey, events}}
	data, err := encodeJSON(doc, "", "  ")
	if err != nil {
		return nil, err
	}
	return append(data, '\n'), nil
}

// removeHooks devuelve data sin los grupos de unicorn; el resto queda igual.
func removeHooks(data []byte, spec hookSpec) ([]byte, error) {
	var err error
	for _, event := range spec.events {
		if data, err = removeElements(data, eventKeys(event), isUnicornGroup); err != nil {
			return nil, err
		}
	}
	return data, nil
}

// containsHooks dice si data tiene algún grupo de unicorn.
func containsHooks(data []byte, spec hookSpec) bool {
	if spec.file == tsExtension {
		return isPiExtension(data)
	}
	for _, event := range spec.events {
		for _, element := range elementsAt(data, eventKeys(event)) {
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
		for _, path := range env.userHookFiles(client, plan.Profiles) {
			changed, err := rewriteFile(path, func(current []byte) ([]byte, error) {
				return mergeHooks(current, binPath, spec)
			})
			switch {
			case errors.Is(err, errUnmergeable):
				snippet, _ := mergeHooks(nil, binPath, spec)
				ui.Warn(fmt.Sprintf(text("%s: no se modificó %s (%v); el bloque para agregar a mano está en Próximos pasos.",
					"%s: %s was not modified (%v); the block to add by hand is in Next steps."), client.Name, path, err))
				next = append(next, NextStep{Client: client.Name, Kind: "manual", File: path, Snippet: string(snippet),
					Text: manualHint(spec, ui.Lang())})
				continue
			case err != nil:
				errs = append(errs, fmt.Errorf("%s: %w", client.Name, err))
				continue
			case changed:
				wrote = true
				ui.Info(fmt.Sprintf(text("%s: hook instalado en %s", "%s: hook installed in %s"), client.Name, path))
			default:
				ui.Info(fmt.Sprintf(text("%s: el hook ya estaba en %s", "%s: hook already in %s"), client.Name, path))
			}
			installed = append(installed, path)
			if err := recordInstallation(env, client.Name, kindHook, path); err != nil {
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

// removeHookEntries quita solo los hooks de unicorn del archivo. Si no queda nada más que un
// objeto de hooks vacío, borra el archivo: así no configura nada y sería un residuo.
func removeHookEntries(item installation, lang language) error {
	client, ok := lookupClient(item.Client)
	if !ok || !hasHook(client) {
		return nil
	}
	spec := *client.hook
	if spec.ownsFile() {
		return removeHookFile(item.File, lang)
	}
	empty, err := stripHooks(item.File, spec)
	if err != nil {
		return fmt.Errorf(lang.text("no se pudieron quitar los hooks de unicorn de %s: %w (quítalos a mano)",
			"could not remove the unicorn hooks from %s: %w (remove them by hand)"), item.File, err)
	}
	if empty {
		return removeHookFile(item.File, lang)
	}
	return nil
}

// stripHooks reescribe file sin los hooks de unicorn y conserva sus permisos. Si queda vacío no
// lo escribe y devuelve true, para que se borre. Un archivo que no existe no es un error.
func stripHooks(file string, spec hookSpec) (empty bool, err error) {
	current, err := os.ReadFile(file)
	if errors.Is(err, fs.ErrNotExist) {
		return false, nil
	}
	if err != nil {
		return false, err
	}
	edited, err := removeHooks(current, spec)
	if err != nil || emptyHookDocument(edited) {
		return err == nil, err
	}
	if bytes.Equal(edited, current) {
		return false, nil
	}
	info, err := os.Stat(file)
	if err != nil {
		return false, err
	}
	return false, writeFile(file, edited, info.Mode().Perm())
}

func removeHookFile(file string, lang language) error {
	if err := removeIfExists(file); err != nil {
		return fmt.Errorf(lang.text("no se pudo borrar %s: %w (bórralo a mano)",
			"could not delete %s: %w (delete it by hand)"), file, err)
	}
	return nil
}

// emptyHookDocument dice si data es un objeto JSON sin otra cosa que un objeto de hooks vacío
// (o vacío del todo). Cualquier otra clave, aunque sea de otra configuración, lo conserva.
func emptyHookDocument(data []byte) bool {
	var doc map[string]json.RawMessage
	if json.Unmarshal(data, &doc) != nil {
		return false
	}
	hooks, ok := doc[hooksKey]
	switch {
	case len(doc) == 0:
		return true
	case len(doc) > 1 || !ok:
		return false
	}
	var events map[string]json.RawMessage
	return json.Unmarshal(hooks, &events) == nil && len(events) == 0
}
