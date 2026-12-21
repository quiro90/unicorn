package main

import (
	"bytes"
	_ "embed"
	"encoding/json"
	"errors"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
)

// Pi y OpenClaw no tienen hooks en un archivo de configuración: los engancha un script propio
// que cargan al arrancar (la extensión de Pi, el plugin de OpenClaw). El Manager lo escribe entero
// desde una plantilla con la ruta del binario; el script llama a `unicorn hook … --agent <x>` y
// aplica la respuesta (paso 00 de hook-pi y de agentes-hermes-openclaw).

// scriptHook es el script de un cliente y lo que va con él.
type scriptHook struct {
	name     string // el archivo, para los avisos ("unicorn.ts", "index.ts")
	template []byte // con __UNICORN_BIN__; su primera línea es la marca que lo reconoce
	// companions son archivos fijos al lado del script (el manifiesto de OpenClaw). Con ellos la
	// carpeta es del plugin: al quitarlo se borran el script y los compañeros, y la carpeta si
	// quedó vacía (otro archivo es de la persona y se queda).
	companions map[string][]byte
}

var (
	//go:embed pi_extension.ts
	piExtensionTemplate []byte
	//go:embed openclaw_plugin.ts
	openclawPluginTemplate []byte
	//go:embed openclaw.plugin.json
	openclawManifest []byte
)

var (
	piScript       = &scriptHook{name: "unicorn.ts", template: piExtensionTemplate}
	openclawScript = &scriptHook{name: "index.ts", template: openclawPluginTemplate,
		companions: map[string][]byte{"openclaw.plugin.json": openclawManifest}}
)

// render es el script con la ruta del binario. El script lanza el proceso sin shell, así que una
// ruta con espacios sirve tal cual.
func (s *scriptHook) render(binPath string) []byte {
	quoted, _ := json.Marshal(filepath.ToSlash(binPath))
	return bytes.Replace(s.template, []byte("__UNICORN_BIN__"), quoted, 1)
}

// mark es la primera línea de la plantilla: un archivo sin ella es de la persona y no se toca.
func (s *scriptHook) mark() []byte {
	line, _, _ := bytes.Cut(s.template, []byte("\n"))
	return line
}

func (s *scriptHook) owns(data []byte) bool { return bytes.HasPrefix(data, s.mark()) }

// merge es el archivo nuevo: el script, salvo que ya haya uno de la persona.
func (s *scriptHook) merge(current []byte, binPath string) ([]byte, error) {
	if len(bytes.TrimSpace(current)) > 0 && !s.owns(current) {
		return nil, fmt.Errorf("%w: ya hay un %s que no escribió Unicorn", errUnmergeable, s.name)
	}
	return s.render(binPath), nil
}

// writeCompanions escribe los archivos que van al lado del script en file.
func (s *scriptHook) writeCompanions(file string) error {
	for name, data := range s.companions {
		if _, err := rewriteFile(filepath.Join(filepath.Dir(file), name), func([]byte) ([]byte, error) { return data, nil }); err != nil {
			return err
		}
	}
	return nil
}

// remove borra el script de file y sus compañeros; con compañeros, también la carpeta si quedó
// vacía. Un script que no escribió unicorn no se toca, ni lo que está a su lado.
func (s *scriptHook) remove(file string, lang language) error {
	current, err := os.ReadFile(file)
	if err != nil && !errors.Is(err, fs.ErrNotExist) {
		return err
	}
	if err == nil && !s.owns(current) {
		return nil
	}
	dir := filepath.Dir(file)
	errs := []error{removeHookFile(file, lang)}
	for name := range s.companions {
		errs = append(errs, removeHookFile(filepath.Join(dir, name), lang))
	}
	if len(s.companions) > 0 {
		os.Remove(dir) // falla si la persona dejó algo adentro: queda
	}
	return errors.Join(errs...)
}
