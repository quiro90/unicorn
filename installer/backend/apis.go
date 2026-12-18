package main

import (
	"fmt"
	"path/filepath"
	"slices"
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
	PauseReason string `json:"pause_reason"`
	PauseUntil  int64  `json:"pause_until"`
}

// readApis pide el estado a unicorn; sin binario (antes de instalar) no hay nada que mostrar y
// la ventana ofrece solo la clave.
func readApis(env environment) (apisReport, bool) {
	var report apisReport
	if cliJSON(env, &report, "apis") != nil {
		return apisReport{}, false
	}
	return report, true
}

// En una instalación nueva puede existir un orden elegido antes de copiar el CLI.
func preinstallPriority(home string) []apiInfo {
	cfg, err := readApisFile(home)
	if err != nil {
		return nil
	}
	priority, _ := cfg["priority"].(map[string]any)
	var ordered []apiInfo
	for group, stage := range map[string]stage{"answers": stageAnswer, "search": stageSearch} {
		items, _ := priority[group].([]any)
		var names []string
		for _, item := range items {
			name, _ := item.(string)
			p, ok := providerNamed(name)
			if !ok || p.stage != stage || slices.Contains(names, name) {
				names = nil
				break
			}
			names = append(names, name)
		}
		for _, name := range names {
			ordered = append(ordered, apiInfo{Name: name})
		}
	}
	return ordered
}

// writeApis deja en apis.toml lo elegido para cada proveedor del plan y borra la entrada de los
// que no están; conserva las secciones que no son de ningún proveedor. Con el archivo ilegible
// no lo toca y avisa: se restablece desde la ventana, sin frenar el resto de la instalación.
func writeApis(plan Plan, env environment, ui UI) error {
	text := ui.Lang().text
	cfg, err := readApisFile(env.home)
	if err != nil {
		ui.Warn(fmt.Sprintf(text(
			"No se pudo leer %s: los modelos y URL elegidos no se guardaron. Restablecelo en Búsquedas Web.",
			"Could not read %s: the chosen models and URLs were not saved. Reset it in Web search."), apisPath(env.home)))
		return nil
	}
	chosen := map[string]choice{}
	for _, c := range plan.Providers {
		chosen[c.provider.name] = c
	}
	// sin instalación completa la ventana no conoce el modelo ni la URL guardados (los lee el
	// CLI): una sección conservada de una desinstalación queda si la elección no trae otra
	keepSaved := !plan.Modify
	for _, p := range providers {
		saved, hasSaved := cfg[p.name]
		delete(cfg, p.name)
		c, ok := chosen[p.name]
		if !ok {
			continue
		}
		if entry := c.entry(); len(entry) > 0 {
			cfg[p.name] = entry
		} else if keepSaved && hasSaved {
			cfg[p.name] = saved
		}
	}
	priority := map[string]any{}
	for group, stage := range map[string]stage{"answers": stageAnswer, "search": stageSearch} {
		var ordered, defaults []string
		for _, c := range plan.Providers {
			if c.provider.stage == stage {
				ordered = append(ordered, c.provider.name)
			}
		}
		for _, p := range providers {
			if _, ok := chosen[p.name]; ok && p.stage == stage {
				defaults = append(defaults, p.name)
			}
		}
		if !slices.Equal(ordered, defaults) {
			priority[group] = ordered
		}
	}
	delete(cfg, "priority")
	if len(priority) > 0 {
		cfg["priority"] = priority
	}
	return saveApis(env, cfg)
}

// resumeApis levanta la pausa de las API con clave nueva: la anterior pudo quedar rechazada. Si el
// CLI no responde, la pausa vence sola.
func resumeApis(plan Plan, env environment) {
	for _, c := range plan.Providers {
		if c.key != "" {
			_, _ = env.cli.run(env.home, "apis", "--resume", c.provider.name)
		}
	}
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
		return removeIfExists(path)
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

// WebSearchLogEntry es una fila del registro de búsquedas web (`unicorn apis --log`).
type WebSearchLogEntry struct {
	ID       int64  `json:"id"`
	At       int64  `json:"at"`
	Agent    string `json:"agent"`
	Query    string `json:"query"`
	URL      string `json:"url"`
	Provider string `json:"provider"`
	Error    string `json:"error"`
	MS       int64  `json:"ms"`
	Chars    int64  `json:"chars"`
}

// WebSearchLog es la salida de `unicorn apis --log`: el tope configurado y las últimas filas.
type WebSearchLog struct {
	Limit   int                 `json:"limit"`
	Entries []WebSearchLogEntry `json:"entries"`
}

// WebSearchLogs devuelve las últimas búsquedas y lecturas web registradas por unicorn.
func (s *ManagerService) WebSearchLogs() (WebSearchLog, error) {
	var out WebSearchLog
	if err := cliJSON(s.env, &out, "apis", "--log"); err != nil {
		return WebSearchLog{}, err
	}
	if out.Entries == nil {
		out.Entries = []WebSearchLogEntry{}
	}
	return out, nil
}

// ClearWebSearchLogs vacía el registro de búsquedas web.
func (s *ManagerService) ClearWebSearchLogs() error {
	_, err := s.env.cli.run(s.env.home, "apis", "--log-clear")
	return err
}

// saveApis escribe cfg al lado, lo hace validar por unicorn y recién entonces lo pone en su
// lugar; sin secciones, el archivo se borra.
func saveApis(env environment, cfg map[string]any) error {
	path := apisPath(env.home)
	if len(cfg) == 0 {
		return removeIfExists(path)
	}
	return writeChecked(env, path, "apis", cfg)
}
