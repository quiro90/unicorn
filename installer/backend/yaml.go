package main

import (
	"bytes"
	"fmt"
	"strings"

	"go.yaml.in/yaml/v3"
)

// Hermes declara sus hooks en el config.yaml de cada perfil (`hooks: <evento>: [{command, …}]`).
// Se edita con los nodos de yaml.v3 para tocar solo las entradas de unicorn: el resto del archivo
// (otras claves, sus hooks, el orden y los comentarios) queda como estaba.

// hookTimeoutSeconds es el `timeout` de cada entrada: el hook responde en milisegundos y Hermes
// espera hasta 60 s por defecto antes de seguir sin él.
const hookTimeoutSeconds = "10"

// mergeYAMLHooks devuelve data con las entradas de unicorn de cada evento: quita las anteriores y
// agrega las de spec.eventsFor (sin las de pre-tool si la terminal del perfil es remota).
func mergeYAMLHooks(data []byte, binPath string, spec hookSpec) ([]byte, error) {
	doc, err := parseYAMLMapping(data)
	if err != nil {
		return nil, err
	}
	hooks, err := mappingValue(doc, hooksKey, true)
	if err != nil {
		return nil, err
	}
	for _, event := range spec.events {
		if entries := lookupMapping(hooks, event.name); entries != nil {
			dropUnicornEntries(entries, spec)
		}
	}
	for _, event := range spec.eventsFor(data) {
		entries, err := mappingValue(hooks, event.name, false)
		if err != nil {
			return nil, err
		}
		entries.Content = append(entries.Content, yamlHookEntry(binPath, spec, event))
	}
	pruneEmptyHooks(doc, hooks)
	return encodeYAML(doc)
}

// removeYAMLHooks devuelve data sin las entradas de unicorn; un evento o `hooks:` que queden
// vacíos se quitan. El archivo es del cliente: nunca queda para borrar.
func removeYAMLHooks(data []byte, spec hookSpec) ([]byte, error) {
	doc, err := parseYAMLMapping(data)
	if err != nil {
		return nil, err
	}
	hooks := lookupMapping(doc, hooksKey)
	if hooks == nil {
		return data, nil
	}
	changed := false
	for _, event := range spec.events {
		if entries := lookupMapping(hooks, event.name); entries != nil {
			changed = dropUnicornEntries(entries, spec) || changed
		}
	}
	if !changed {
		return data, nil
	}
	pruneEmptyHooks(doc, hooks)
	return encodeYAML(doc)
}

// yamlHasHooks dice si data tiene alguna entrada de unicorn.
func yamlHasHooks(data []byte, spec hookSpec) bool {
	doc, err := parseYAMLMapping(data)
	if err != nil {
		return false
	}
	hooks := lookupMapping(doc, hooksKey)
	for _, event := range spec.events {
		if entries := lookupMapping(hooks, event.name); entries != nil {
			for _, entry := range entries.Content {
				if isUnicornYAMLEntry(entry, spec) {
					return true
				}
			}
		}
	}
	return false
}

// yamlHookEntry es la entrada de un evento: matcher (si lo hay), comando y timeout.
func yamlHookEntry(binPath string, spec hookSpec, event hookEvent) *yaml.Node {
	entry := &yaml.Node{Kind: yaml.MappingNode, Tag: "!!map"}
	add := func(key, value, tag string) {
		entry.Content = append(entry.Content, scalar(key, "!!str"), scalar(value, tag))
	}
	if event.matcher != "" {
		add("matcher", event.matcher, "!!str")
	}
	add("command", hookCommand(binPath, spec, event), "!!str")
	add("timeout", hookTimeoutSeconds, "!!int")
	return entry
}

// isUnicornYAMLEntry reconoce una entrada escrita por el instalador: `… hook <evento> --agent <x>`.
func isUnicornYAMLEntry(entry *yaml.Node, spec hookSpec) bool {
	command := lookupMapping(entry, "command")
	return command != nil && command.Kind == yaml.ScalarNode &&
		strings.Contains(command.Value, " hook ") && strings.Contains(command.Value, "--agent "+spec.agent)
}

// dropUnicornEntries quita de la secuencia las entradas de unicorn; dice si quitó alguna.
func dropUnicornEntries(entries *yaml.Node, spec hookSpec) bool {
	kept := entries.Content[:0]
	for _, entry := range entries.Content {
		if !isUnicornYAMLEntry(entry, spec) {
			kept = append(kept, entry)
		}
	}
	dropped := len(kept) != len(entries.Content)
	entries.Content = kept
	return dropped
}

// pruneEmptyHooks quita los eventos sin entradas y `hooks:` si queda vacío.
func pruneEmptyHooks(doc, hooks *yaml.Node) {
	content := hooks.Content[:0]
	for i := 0; i+1 < len(hooks.Content); i += 2 {
		if value := hooks.Content[i+1]; value.Kind != yaml.SequenceNode || len(value.Content) > 0 {
			content = append(content, hooks.Content[i], value)
		}
	}
	hooks.Content = content
	if len(hooks.Content) == 0 {
		removeKey(doc, hooksKey)
	}
}

// parseYAMLMapping es el mapa raíz de data (uno vacío si data está vacío). Otra forma no se toca.
func parseYAMLMapping(data []byte) (*yaml.Node, error) {
	if len(bytes.TrimSpace(data)) == 0 {
		return &yaml.Node{Kind: yaml.MappingNode, Tag: "!!map"}, nil
	}
	var file yaml.Node
	if err := yaml.Unmarshal(data, &file); err != nil {
		return nil, fmt.Errorf("%w: %v", errUnmergeable, err)
	}
	if file.Kind != yaml.DocumentNode || len(file.Content) != 1 || file.Content[0].Kind != yaml.MappingNode {
		return nil, fmt.Errorf("%w: la raíz no es un mapa", errUnmergeable)
	}
	return file.Content[0], nil
}

// mappingValue es el valor de key en m, que se crea si falta: un mapa (mapping) o una secuencia.
func mappingValue(m *yaml.Node, key string, mapping bool) (*yaml.Node, error) {
	kind, tag := yaml.SequenceNode, "!!seq"
	if mapping {
		kind, tag = yaml.MappingNode, "!!map"
	}
	if value := lookupMapping(m, key); value != nil {
		if value.Kind != kind {
			return nil, fmt.Errorf("%w: %s tiene una forma inesperada", errUnmergeable, key)
		}
		return value, nil
	}
	value := &yaml.Node{Kind: kind, Tag: tag}
	m.Content = append(m.Content, scalar(key, "!!str"), value)
	return value, nil
}

// lookupMapping es el valor de key en el mapa m; nil si m no es un mapa o no la tiene.
func lookupMapping(m *yaml.Node, key string) *yaml.Node {
	if m == nil || m.Kind != yaml.MappingNode {
		return nil
	}
	for i := 0; i+1 < len(m.Content); i += 2 {
		if m.Content[i].Value == key {
			return m.Content[i+1]
		}
	}
	return nil
}

func removeKey(m *yaml.Node, key string) {
	for i := 0; i+1 < len(m.Content); i += 2 {
		if m.Content[i].Value == key {
			m.Content = append(m.Content[:i], m.Content[i+2:]...)
			return
		}
	}
}

func scalar(value, tag string) *yaml.Node {
	return &yaml.Node{Kind: yaml.ScalarNode, Tag: tag, Value: value}
}

func encodeYAML(doc *yaml.Node) ([]byte, error) {
	var out bytes.Buffer
	encoder := yaml.NewEncoder(&out)
	encoder.SetIndent(2)
	if err := encoder.Encode(doc); err != nil {
		return nil, err
	}
	if err := encoder.Close(); err != nil {
		return nil, err
	}
	return out.Bytes(), nil
}
