package main

import (
	"fmt"
	"strings"
)

// Scope indica dónde se instalan la skill y el registro del MCP.
type Scope string

const (
	scopeProject Scope = "project"
	scopeUser    Scope = "user"
)

// Engine es el motor semántico elegido; coincide con `semantic` de config.toml.
type Engine string

const (
	engineNone   Engine = "none"
	enginePotion Engine = "potion"
	engineQwen   Engine = "qwen"
)

// Plan es el resultado común del asistente y de los flags. Los pasos de
// instalación (modelos, skill, MCP) lo reciben sin modificarlo.
type Plan struct {
	Lang    language
	Scope   Scope
	Project string // ruta absoluta; vacía si Scope es scopeUser
	Clients []Client
	// ClaudeProfiles son los perfiles de Claude Code elegidos (alcance de
	// usuario): directorios de configuración como ~/.claude o ~/.claude-personal.
	ClaudeProfiles []string
	Skill          bool
	// Agents agrega el bloque de unicorn al AGENTS.md del proyecto (opcional, solo proyecto).
	Agents bool
	MCP    bool
	Engine Engine
	Rerank bool // solo con engineQwen
	// OtherMCP usa los servidores MCP de los clientes como fuente (sources.toml
	// sin `mcp`); FoundMCP son los detectados, solo para el resumen.
	OtherMCP bool
	FoundMCP []string
	// Brave activa Brave Search; BraveKey es su API key, que solo va al almacén
	// seguro del sistema.
	Brave    bool
	BraveKey sensitive
	NoPath   bool // no tocar el PATH del usuario (--no-path)
	// Uninstall indica que la persona eligió desinstalar todo; el resto del plan queda vacío.
	Uninstall bool
}

func parseScope(value string) (Scope, error) {
	switch scope := Scope(value); scope {
	case scopeProject, scopeUser:
		return scope, nil
	}
	return "", fmt.Errorf("alcance inválido %q (project, user)", value)
}

func parseEngine(value string) (Engine, error) {
	switch engine := Engine(value); engine {
	case engineNone, enginePotion, engineQwen:
		return engine, nil
	}
	return "", fmt.Errorf("motor inválido %q (qwen, potion, none)", value)
}

func parseComponents(value string) (skill, mcp bool, err error) {
	for item := range strings.SplitSeq(value, ",") {
		switch strings.TrimSpace(item) {
		case "skill":
			skill = true
		case "mcp":
			mcp = true
		default:
			return false, false, fmt.Errorf("componente inválido %q (skill, mcp)", strings.TrimSpace(item))
		}
	}
	return skill, mcp, nil
}

// summary describe el plan para que la persona lo confirme.
func (plan Plan) summary() string {
	text := plan.Lang.text
	var components []string
	if plan.Skill {
		components = append(components, "skill")
	}
	if plan.MCP {
		components = append(components, "MCP")
	}
	names := make([]string, len(plan.Clients))
	for i, client := range plan.Clients {
		names[i] = client.Name
	}
	scope := text("todos los proyectos (usuario)", "all projects (user)")
	if plan.Scope == scopeProject {
		scope = text("proyecto ", "project ") + plan.Project
	}
	engine := string(plan.Engine)
	if plan.Rerank {
		engine += " + reranker"
	}

	var out strings.Builder
	fmt.Fprintln(&out, text("Resumen de la instalación:", "Installation summary:"))
	fmt.Fprintf(&out, "  %-12s %s\n", text("Alcance:", "Scope:"), scope)
	fmt.Fprintf(&out, "  %-12s %s\n", text("Clientes:", "Clients:"), strings.Join(names, ", "))
	if len(plan.ClaudeProfiles) > 0 {
		fmt.Fprintf(&out, "  %-12s %s\n", text("Perfiles:", "Profiles:"), strings.Join(plan.ClaudeProfiles, ", "))
	}
	fmt.Fprintf(&out, "  %-12s %s\n", text("Componentes:", "Components:"), strings.Join(components, ", "))
	fmt.Fprintf(&out, "  %-12s %s\n", text("Motor:", "Engine:"), engine)
	fmt.Fprintf(&out, "  %-12s %s\n", text("Fuentes:", "Sources:"), plan.sourcesSummary())
	return out.String()
}

// sensitive es un valor que nunca debe mostrarse: ni en logs ni al imprimir el plan.
type sensitive string

func (sensitive) String() string   { return "***" }
func (sensitive) GoString() string { return `"***"` }

// sourcesSummary resume las fuentes activas en una línea.
func (plan Plan) sourcesSummary() string {
	text := plan.Lang.text
	parts := []string{fmt.Sprintf("web (%s)", strings.Join(freeWebSources, ", "))}
	if plan.Brave {
		parts = append(parts, "Brave ✓")
	}
	switch {
	case !plan.OtherMCP:
		parts = append(parts, text("otros MCP: desactivado", "other MCP: off"))
	case len(plan.FoundMCP) == 0:
		parts = append(parts, text("otros MCP: ninguno detectado", "other MCP: none found"))
	default:
		parts = append(parts, text("otros MCP: se intentará con ", "other MCP: will try ")+strings.Join(plan.FoundMCP, ", "))
	}
	return strings.Join(parts, " · ")
}
