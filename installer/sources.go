package main

import (
	"bytes"
	"encoding/json"
	"maps"
	"os"
	"path/filepath"
	"runtime"
	"slices"
	"strings"

	"github.com/pelletier/go-toml/v2"
)

// Claves de sources.toml que maneja el instalador (sources/config.rs).
const (
	keyMCP  = "mcp"
	keyKeys = "keys"

	// braveSource es la fuente que necesita key; su id en el almacén es braveKeyID.
	braveSource = "brave"
	braveKeyID  = "UNICORN_KEY_BRAVE"

	keysComment = "# Id de cada key en el almacén seguro del sistema (o variable de entorno).\n"
)

func sourcesPath(home string) string { return filepath.Join(home, "sources.toml") }

// freeWebSources son las fuentes web que funcionan sin configurar (los nombres
// de unicorn-core sources/web); siempre están activas.
var freeWebSources = []string{"wikipedia", "stackoverflow", "github", "hackernews", "arxiv", "crates", "npm", "pypi", "ddg"}

// webSources son las fuentes web activas del plan: las gratuitas y, si se
// activó, brave.
func (plan Plan) webSources() []string {
	if plan.Brave {
		return append(slices.Clone(freeWebSources), braveSource)
	}
	return freeWebSources
}

// detectMCPServers devuelve, ordenados y sin repetir, los nombres de los
// servidores MCP locales (stdio) que declaran los clientes, en sus archivos de
// usuario y, si project no está vacío, en los del proyecto. Solo se leen los
// nombres: la definición (y su env) se queda en el cliente.
func detectMCPServers(env environment, project string) []string {
	var names []string
	for _, client := range clients {
		spec, ok := mcpSpecs[client.Name]
		if !ok {
			continue
		}
		files := env.userMCPFiles(client, spec, env.claudeProfiles())
		if project != "" && spec.projectFile != "" {
			files = append(files, filepath.Join(project, filepath.FromSlash(spec.projectFile)))
		}
		for _, file := range files {
			data, _ := os.ReadFile(file) // un archivo ausente no tiene servidores
			found := []map[string]any{spec.servers(data)}
			if client.Name == claudeCodeName && project != "" {
				found = append(found, claudeProjectServers(data, project))
			}
			for _, servers := range found {
				for name, entry := range servers {
					if name != mcpServerName && isLocalServer(entry) {
						names = append(names, name)
					}
				}
			}
		}
	}
	slices.Sort(names)
	return slices.Compact(names)
}

// claudeProjectServers son los servidores de projects.<ruta>.mcpServers de un
// .claude.json: los de project o de la carpeta ascendente más cercana que figure.
func claudeProjectServers(data []byte, project string) map[string]any {
	var config struct {
		Projects map[string]struct {
			Servers map[string]any `json:"mcpServers"`
		} `json:"projects"`
	}
	if json.Unmarshal(data, &config) != nil {
		return nil
	}
	for dir := project; ; dir = filepath.Dir(dir) {
		for path, entry := range config.Projects {
			if pathKey(path) == pathKey(dir) {
				return entry.Servers
			}
		}
		if filepath.Dir(dir) == dir {
			return nil
		}
	}
}

// pathKey es una ruta comparable: con "/" como separador, sin la barra final y,
// en Windows, sin distinguir mayúsculas (así C:/a y c:/a coinciden).
func pathKey(path string) string {
	key := strings.TrimRight(filepath.ToSlash(path), "/")
	if runtime.GOOS == "windows" {
		key = strings.ToLower(key)
	}
	return key
}

// isLocalServer dice si la entrada de un cliente arranca un proceso local: tiene
// comando y no está apagada ni es remota.
func isLocalServer(entry any) bool {
	fields, _ := entry.(map[string]any)
	if fields["disabled"] == true || fields["enabled"] == false {
		return false
	}
	_, hasCommand := fields["command"]
	kind, _ := fields["type"].(string)
	return hasCommand && !slices.Contains([]string{"http", "sse", "streamable-http", "remote"}, strings.ToLower(kind))
}

// applySources pone en sources las claves de las fuentes elegidas y conserva
// las demás (`web` no se escribe: sin ella valen todas las preseteadas). Las
// entradas [mcp.x] vacías se tratan como del instalador y se quitan; las que
// tienen contenido (command, mapping) son de la persona y no se tocan. Con
// otros MCP activos se omite `mcp` si no queda ninguna entrada propia, y el
// runtime ofrece todos los servidores stdio descubiertos; si no, `mcp` queda
// presente (vacía) y no se ofrece ninguno.
func applySources(sources map[string]any, plan Plan) {
	servers, _ := sources[keyMCP].(map[string]any)
	maps.DeleteFunc(servers, func(_ string, entry any) bool {
		fields, ok := entry.(map[string]any)
		return ok && len(fields) == 0
	})
	switch {
	case len(servers) > 0:
		sources[keyMCP] = servers
	case plan.OtherMCP:
		delete(sources, keyMCP)
	default:
		sources[keyMCP] = map[string]any{}
	}

	if plan.Brave {
		keys, _ := sources[keyKeys].(map[string]any)
		if keys == nil {
			keys = map[string]any{}
		}
		keys[braveSource] = braveKeyID
		sources[keyKeys] = keys
	}
}

// writeSources escribe <home>/sources.toml según el plan y devuelve su ruta.
func writeSources(home string, plan Plan) (string, error) {
	path := sourcesPath(home)
	sources, err := readTOML(path)
	if err != nil {
		return "", err
	}
	applySources(sources, plan)
	data, err := toml.Marshal(sources)
	if err != nil {
		return "", err
	}
	data = bytes.Replace(data, []byte("[keys]"), []byte(keysComment+"[keys]"), 1)
	return path, writeFile(path, data)
}
