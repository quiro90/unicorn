package main

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"

	"github.com/pelletier/go-toml/v2"
)

type mcpFormat uint8

const (
	formatJSON mcpFormat = iota
	formatTOML
)

// mcpSpec describe dónde y cómo registra un cliente los servidores MCP.
// Un archivo vacío significa que el cliente no lo tiene en ese alcance.
type mcpSpec struct {
	format      mcpFormat
	projectFile string                          // relativo al proyecto
	userFile    string                          // relativo al home del usuario
	root        []string                        // ruta JSON del objeto que contiene los servidores
	entry       func(command string) jsonObject // entrada JSON del servidor (no se usa con TOML)
}

// mcpSpecs es la tabla por nombre de cliente; los clientes ausentes no tienen
// MCP documentado y reciben solo la skill. Fuentes en 04-mcp.md.
var mcpSpecs = map[string]mcpSpec{
	"Claude Code":    {projectFile: ".mcp.json", userFile: ".claude.json", root: []string{"mcpServers"}, entry: commandEntry},
	"Codex":          {format: formatTOML, projectFile: ".codex/config.toml", userFile: ".codex/config.toml"},
	"GitHub Copilot": {projectFile: ".vscode/mcp.json", root: []string{"servers"}, entry: typedEntry},
	"Cursor":         {projectFile: ".cursor/mcp.json", userFile: ".cursor/mcp.json", root: []string{"mcpServers"}, entry: typedEntry},
	"OpenCode":       {projectFile: "opencode.json", userFile: ".config/opencode/opencode.json", root: []string{"mcp", "servers"}, entry: localEntry},
	"Gemini CLI":     {projectFile: ".gemini/settings.json", userFile: ".gemini/settings.json", root: []string{"mcpServers"}, entry: commandEntry},
	"Qwen Code":      {projectFile: ".qwen/settings.json", userFile: ".qwen/settings.json", root: []string{"mcpServers"}, entry: commandEntry},
	"Antigravity":    {projectFile: ".agents/mcp_config.json", userFile: ".gemini/config/mcp_config.json", root: []string{"mcpServers"}, entry: commandEntry},
}

func commandEntry(command string) jsonObject {
	return jsonObject{{"command", command}, {"args", []string{"mcp"}}}
}

func typedEntry(command string) jsonObject {
	return append(jsonObject{{"type", "stdio"}}, commandEntry(command)...)
}

// localEntry es la forma de OpenCode: el comando y sus argumentos en un arreglo.
func localEntry(command string) jsonObject {
	return jsonObject{{"type", "local"}, {"command", []string{command, "mcp"}}}
}

// merge devuelve data con la entrada unicorn registrada.
func (spec mcpSpec) merge(data []byte, command string) ([]byte, error) {
	if spec.format == formatTOML {
		return mergeTOML(data, command)
	}
	return mergeJSON(data, spec.root, spec.entry(command))
}

// targets elige los archivos según el alcance. fallback es true si el cliente
// solo tiene configuración de usuario y se pidió alcance de proyecto. Devuelve
// una lista vacía si el cliente no tiene archivo en ese alcance.
func (spec mcpSpec) targets(client Client, plan Plan, env environment) (paths []string, fallback bool) {
	if plan.Scope == scopeProject && spec.projectFile != "" {
		return []string{filepath.Join(plan.Project, filepath.FromSlash(spec.projectFile))}, false
	}
	return env.userMCPFiles(client, spec, plan.ClaudeProfiles), plan.Scope == scopeProject
}

// servers devuelve las entradas del objeto de servidores de data; nil si no
// hay o el archivo no se puede leer (por ejemplo, JSONC).
func (spec mcpSpec) servers(data []byte) map[string]any {
	if spec.format == formatTOML {
		var parsed struct {
			Servers map[string]any `toml:"mcp_servers"`
		}
		if toml.Unmarshal(data, &parsed) != nil {
			return nil
		}
		return parsed.Servers
	}
	var node any
	if json.Unmarshal(data, &node) != nil {
		return nil
	}
	for _, key := range spec.root {
		object, _ := node.(map[string]any)
		if node = object[key]; node == nil {
			return nil
		}
	}
	servers, _ := node.(map[string]any)
	return servers
}

// contains dice si data ya registra la entrada unicorn.
func (spec mcpSpec) contains(data []byte) bool {
	return spec.servers(data)[mcpServerName] != nil
}

// remove devuelve data sin la entrada unicorn; el resto queda igual.
func (spec mcpSpec) remove(data []byte) ([]byte, error) {
	if spec.format == formatTOML {
		return removeTOML(data)
	}
	return removeJSON(data, spec.root)
}

// installMCP registra el servidor `unicorn mcp` (con la ruta absoluta binPath)
// en la configuración MCP de cada cliente del plan; no hace nada si plan.MCP
// es false.
func installMCP(plan Plan, binPath string, env environment, ui UI) error {
	if !plan.MCP {
		return nil
	}
	command := filepath.ToSlash(binPath)
	var errs []error
	for _, client := range plan.Clients {
		if err := registerClient(client, plan, command, env, ui); err != nil {
			errs = append(errs, fmt.Errorf("%s: %w", client.Name, err))
		}
	}
	return errors.Join(errs...)
}

func registerClient(client Client, plan Plan, command string, env environment, ui UI) error {
	text := ui.Lang().text
	spec, ok := mcpSpecs[client.Name]
	if !ok {
		ui.Warn(fmt.Sprintf(text("%s: sin MCP documentado, solo recibe la skill", "%s: no documented MCP support, it only gets the skill"), client.Name))
		return nil
	}
	paths, fallback := spec.targets(client, plan, env)
	if len(paths) == 0 {
		ui.Warn(fmt.Sprintf(text("%s: no tiene configuración MCP en este alcance, se omite", "%s: has no MCP configuration in this scope, skipped"), client.Name))
		return nil
	}
	for _, path := range paths {
		if fallback {
			ui.Warn(fmt.Sprintf(text("%s: solo tiene configuración de usuario; se usa %s", "%s: only has user configuration; using %s"), client.Name, path))
		}
		changed, err := editMCPFile(path, func(current []byte) ([]byte, error) { return spec.merge(current, command) })
		switch {
		case errors.Is(err, errUnmergeable):
			showManualEntry(client, path, spec, command, err, ui)
			continue
		case err != nil:
			return err
		case changed:
			ui.Info(fmt.Sprintf(text("%s: MCP registrado en %s", "%s: MCP registered in %s"), client.Name, path))
		default:
			ui.Info(fmt.Sprintf(text("%s: MCP ya estaba registrado en %s", "%s: MCP already registered in %s"), client.Name, path))
		}
		if err := recordInstallation(env, plan, client.Name, kindMCP, path); err != nil {
			return err
		}
	}
	return nil
}

// editMCPFile reescribe path con el resultado de edit, con respaldo del
// archivo previo. Devuelve false si el archivo quedó igual.
func editMCPFile(path string, edit func(current []byte) ([]byte, error)) (changed bool, err error) {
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

// showManualEntry explica por qué no se tocó el archivo y muestra la entrada.
func showManualEntry(client Client, path string, spec mcpSpec, command string, cause error, ui UI) {
	text := ui.Lang().text
	snippet, _ := spec.merge(nil, command) // sobre un archivo vacío no falla
	ui.Warn(fmt.Sprintf(text(
		"%s: no se modificó %s (%v). Agregá esta entrada a mano:\n%s",
		"%s: %s was not modified (%v). Add this entry by hand:\n%s"),
		client.Name, path, cause, snippet))
}
