package main

import (
	"fmt"
	"strings"
)

// Plan es el resultado común del asistente y de los flags. Todo se instala para el usuario
// actual (~/.unicorn, sus clientes y su almacén seguro); los pasos de instalación lo reciben
// sin modificarlo. Cada cliente recibe la skill y, si lo soporta, el hook.
type Plan struct {
	Lang    language
	Clients []Client
	// ClaudeProfiles y CodexProfiles son las carpetas de configuración elegidas de esos
	// clientes (~/.claude, ~/.claude-personal…).
	ClaudeProfiles []string
	CodexProfiles  []string
	// Providers son las API elegidas, con su clave (que solo va al almacén seguro).
	Providers []choice
	NoPath    bool // no tocar el PATH del usuario (--no-path)
	// Modify indica que ya había una instalación: se cambia lo elegido y se quita lo que se
	// desmarcó.
	Modify bool
	// Uninstall indica que la persona eligió desinstalar todo; el resto del plan queda vacío.
	Uninstall bool
}

// summary describe el plan para que la persona lo confirme. Nunca muestra claves.
func (plan Plan) summary() string {
	text := plan.Lang.text
	names := make([]string, len(plan.Clients))
	for i, client := range plan.Clients {
		integration := "skill"
		if hasHook(client) {
			integration = "hook + skill"
		}
		names[i] = fmt.Sprintf("%s (%s)", client.Name, integration)
	}
	var out strings.Builder
	title := text("Resumen de la instalación:", "Installation summary:")
	if plan.Modify {
		title = text("Resumen de los cambios:", "Summary of the changes:")
	}
	fmt.Fprintln(&out, title)
	fmt.Fprintf(&out, "  %-12s %s\n", text("Clientes:", "Clients:"), strings.Join(names, ", "))
	if profiles := append(append([]string{}, plan.ClaudeProfiles...), plan.CodexProfiles...); len(profiles) > 0 {
		fmt.Fprintf(&out, "  %-12s %s\n", text("Perfiles:", "Profiles:"), strings.Join(profiles, ", "))
	}
	fmt.Fprintf(&out, "  %-12s Blink (code 16M + multilingual 64M, ~318 MB)\n", text("Motor:", "Engine:"))
	fmt.Fprintf(&out, "  %-12s %s\n", text("Web:", "Web:"), plan.webSummary(text))
	return out.String()
}

// webSummary resume la búsqueda web en una línea: el WSM y las API activas por etapa.
func (plan Plan) webSummary(text func(es, en string) string) string {
	parts := []string{fmt.Sprintf("WSM (%s)", strings.Join(freeEngines, ", "))}
	for _, s := range []stage{stageAnswer, stageSearch} {
		var names []string
		for _, c := range plan.Providers {
			if c.provider.stage == s {
				names = append(names, c.provider.label)
			}
		}
		if len(names) == 0 {
			continue
		}
		label := text("respuesta: ", "answers: ")
		if s == stageSearch {
			label = text("búsqueda: ", "search: ")
		}
		parts = append(parts, label+strings.Join(names, " → "))
	}
	return strings.Join(parts, " · ")
}

// sensitive es un valor que nunca debe mostrarse: ni en logs ni al imprimir el plan.
type sensitive string

func (sensitive) String() string   { return "***" }
func (sensitive) GoString() string { return `"***"` }
