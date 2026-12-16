package main

import "go.yaml.in/yaml/v3"

// Hermes corre sus hooks de shell en esta máquina, pero su `terminal` puede correr en Docker,
// SSH u otro backend, donde no está `unicorn`. El evento no lo dice, así que el Manager lo mira
// en el config.yaml del perfil al instalar (paso 00 de agentes-hermes-openclaw).

// hermesRemoteTerminal dice si el config.yaml de un perfil corre su terminal fuera de esta
// máquina: `terminal.backend` distinto de `local` (sin valor es local).
func hermesRemoteTerminal(data []byte) bool {
	doc, err := parseYAMLMapping(data)
	if err != nil {
		return false
	}
	backend := lookupMapping(lookupMapping(doc, "terminal"), "backend")
	return backend != nil && backend.Kind == yaml.ScalarNode && backend.Value != "" && backend.Value != "local"
}
