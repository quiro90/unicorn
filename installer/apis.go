package main

import (
	"encoding/json"
	"errors"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"strings"

	"github.com/pelletier/go-toml/v2"
)

// <home>/apis.toml guarda el modelo y la URL que la persona eligió para cada API inteligente y
// cada motor de pago (unicorn-core sources/apis.rs). Qué API existen, su modelo recomendado, su
// alternativa y las reglas las dice Rust con `unicorn apis`: el Manager no las repite. Lo
// recomendado no se escribe, así una versión nueva de Unicorn lo mejora sola.
func apisPath(home string) string { return filepath.Join(home, "apis.toml") }

// apisReport es la salida de `unicorn apis`.
type apisReport struct {
	FileError string    `json:"file_error"`
	APIs      []apiInfo `json:"apis"`
}

type apiInfo struct {
	Name        string `json:"name"`
	Recommended string `json:"recommended"`
	Alternative string `json:"alternative"`
	Model       string `json:"model"`
	URL         string `json:"url"`
	Problem     string `json:"problem"`
}

// readApis pide el estado a unicorn; sin binario (antes de instalar) no hay nada que mostrar y
// la ventana ofrece solo la clave.
func readApis(env environment) (apisReport, bool) {
	var report apisReport
	data, err := env.memory.run(env.home, "apis")
	if err != nil || json.Unmarshal(data, &report) != nil {
		return apisReport{}, false
	}
	return report, true
}

// writeApis deja en apis.toml lo elegido para cada proveedor del plan y borra la entrada de los
// que no están; conserva las secciones que no son de ningún proveedor. Con el archivo ilegible
// no lo toca y avisa: se restablece desde la ventana, sin frenar el resto de la instalación.
func writeApis(plan Plan, env environment, ui UI) error {
	text := ui.Lang().text
	cfg, err := readApisFile(env.home)
	if err != nil {
		ui.Warn(fmt.Sprintf(text(
			"No se pudo leer %s: los modelos y URL elegidos no se guardaron. Restablecelo en API.",
			"Could not read %s: the chosen models and URLs were not saved. Reset it in API."), apisPath(env.home)))
		return nil
	}
	chosen := map[string]choice{}
	for _, c := range plan.Providers {
		chosen[c.provider.name] = c
	}
	for _, p := range providers {
		delete(cfg, p.name)
		if c, ok := chosen[p.name]; ok {
			if entry := c.entry(); len(entry) > 0 {
				cfg[p.name] = entry
			}
		}
	}
	return saveApis(env, cfg)
}

// entry es la sección de apis.toml de una elección; vacía si quedó lo recomendado.
func (c choice) entry() map[string]any {
	entry := map[string]any{}
	if c.model != "" {
		entry["model"] = c.model
	}
	if c.url != "" {
		entry["url"] = c.url
	}
	return entry
}

// ResetApis vuelve a lo recomendado: sin nombres borra apis.toml entero (el caso de un
// archivo ilegible); con nombres, solo esas secciones.
func (s *ManagerService) ResetApis(names []string) error {
	path := apisPath(s.env.home)
	if len(names) == 0 {
		if err := os.Remove(path); err != nil && !errors.Is(err, fs.ErrNotExist) {
			return err
		}
		return nil
	}
	cfg, err := readApisFile(s.env.home)
	if err != nil {
		return err
	}
	for _, name := range names {
		delete(cfg, name)
	}
	return saveApis(s.env, cfg)
}

func readApisFile(home string) (map[string]any, error) {
	return readTOML(apisPath(home))
}

// saveApis escribe cfg al lado, lo hace validar por unicorn y recién entonces lo pone en su
// lugar; sin secciones, el archivo se borra.
func saveApis(env environment, cfg map[string]any) error {
	path := apisPath(env.home)
	if len(cfg) == 0 {
		if err := os.Remove(path); err != nil && !errors.Is(err, fs.ErrNotExist) {
			return err
		}
		return nil
	}
	data, err := toml.Marshal(cfg)
	if err != nil {
		return err
	}
	candidate := path + ".check"
	if err := writeFile(candidate, data); err != nil {
		return err
	}
	defer os.Remove(candidate)
	if _, err := env.memory.run(env.home, "apis", "--check", candidate); err != nil {
		return fmt.Errorf("%s", strings.TrimSpace(strings.TrimPrefix(strings.TrimSpace(err.Error()), "error:")))
	}
	return os.Rename(candidate, path)
}
