package main

import (
	"fmt"
	"os"
	"path/filepath"
	"slices"
)

// buildPlan completa el Plan: usa los flags que se pasaron y, para el resto,
// pregunta (asistente) o toma el valor por defecto (--yes).
func buildPlan(opts options, menu *terminal, env environment) (Plan, error) {
	ask := !opts.yes
	plan := Plan{Lang: opts.lang, Scope: opts.scope, Clients: opts.clients, Skill: opts.skill, MCP: opts.mcp, Engine: opts.engine}

	if plan.Lang == "" {
		plan.Lang = spanish
		if ask {
			choice, err := menu.choose("Idioma / Language", []string{"Español", "English"}, 0)
			if err != nil {
				return Plan{}, err
			}
			plan.Lang = []language{spanish, english}[choice]
		}
	}
	menu.language = plan.Lang
	text := plan.Lang.text
	if opts.uninstall {
		return Plan{Lang: plan.Lang, Uninstall: true}, nil
	}

	if plan.Scope == "" {
		plan.Scope = scopeProject
		if ask {
			scopes := []string{
				text("Solo este proyecto", "This project only"),
				text("Para todos mis proyectos (usuario)", "For all my projects (user)"),
			}
			found, err := detect(env)
			if err != nil {
				return Plan{}, err
			}
			if found.any() {
				global, project := found.counts()
				scopes = append(scopes, fmt.Sprintf(text("Desinstalar todo (%d globales, %d en proyectos)", "Uninstall everything (%d global, %d in projects)"), global, project))
			}
			choice, err := menu.choose(text("¿Dónde instalar?", "Where to install?"), scopes, 0)
			if err != nil {
				return Plan{}, err
			}
			if choice == 2 {
				return Plan{Lang: plan.Lang, Uninstall: true}, nil
			}
			plan.Scope = []Scope{scopeProject, scopeUser}[choice]
		}
	}

	base := env.userHome
	if plan.Scope == scopeProject {
		project, err := resolveProject(opts.project)
		if err != nil {
			return Plan{}, err
		}
		plan.Project, base = project, project
	}

	if plan.Clients == nil {
		plan.Clients = defaultClients(base)
		if ask {
			var err error
			if plan.Clients, err = askClients(menu, plan.Clients); err != nil {
				return Plan{}, err
			}
		}
	}

	if plan.Scope == scopeUser && slices.ContainsFunc(plan.Clients, func(client Client) bool { return client.Name == claudeCodeName }) {
		var err error
		if plan.ClaudeProfiles, err = chooseProfiles(menu, env.claudeProfiles(), ask); err != nil {
			return Plan{}, err
		}
	}

	if !opts.componentsSet {
		plan.Skill, plan.MCP = true, true
		if ask {
			choice, err := menu.choose(text("¿Qué instalar?", "What to install?"), []string{
				text("Skill y MCP", "Skill and MCP"), "Skill", "MCP",
			}, 0)
			if err != nil {
				return Plan{}, err
			}
			plan.Skill, plan.MCP = choice != 2, choice != 1
		}
	}

	if plan.Engine == "" {
		plan.Engine = engineNone
		if ask {
			choice, err := menu.choose(text("Motor semántico", "Semantic engine"), []string{
				text("Qwen: mejores resultados, requiere un PC más potente", "Qwen: best results, needs a more powerful PC"),
				text("potion: rápido", "potion: fast"),
				text("Ninguno: solo búsqueda léxica", "None: lexical search only"),
			}, 2)
			if err != nil {
				return Plan{}, err
			}
			plan.Engine = []Engine{engineQwen, enginePotion, engineNone}[choice]
		}
	}

	if err := askSources(&plan, opts, menu, env, ask); err != nil {
		return Plan{}, err
	}

	plan.Rerank = opts.rerank
	plan.NoPath = opts.noPath
	plan.Agents = opts.agentsMD && plan.Scope == scopeProject
	if ask && plan.Scope == scopeProject && !plan.Agents {
		var err error
		question := text("¿Agregar a AGENTS.md del proyecto 4 líneas sobre cuándo usar unicorn? (el agente las ve siempre)",
			"Add 4 lines to the project's AGENTS.md on when to use unicorn? (the agent always sees them)")
		if plan.Agents, err = menu.confirm(question, false); err != nil {
			return Plan{}, err
		}
	}
	if opts.rerank && plan.Engine != engineQwen {
		return Plan{}, usageError{"--rerank solo se puede usar con --engine qwen"}
	}
	if ask && plan.Engine == engineQwen && !plan.Rerank {
		var err error
		if plan.Rerank, err = menu.confirm(text("¿Instalar también el reranker? (+639 MB)", "Also install the reranker? (+639 MB)"), false); err != nil {
			return Plan{}, err
		}
	}
	return plan, nil
}

// askSources completa las dos decisiones sobre fuentes: usar los otros MCP y
// activar Brave. Las fuentes web gratuitas no se preguntan: siempre están activas.
func askSources(plan *Plan, opts options, menu *terminal, env environment, ask bool) error {
	text := plan.Lang.text
	var err error
	switch {
	case opts.otherMCP != nil:
		plan.OtherMCP = *opts.otherMCP
	case ask:
		plan.OtherMCP, err = menu.confirm(text(
			"¿Usar tus otros MCP como fuentes de búsqueda? (experimental) Se intenta con los configurados en tus clientes; los que no funcionen se ignoran.",
			"Use your other MCP servers as search sources? (experimental) It tries the ones configured in your clients; those that fail are ignored."), false)
		if err != nil {
			return err
		}
	}
	if plan.OtherMCP {
		plan.FoundMCP = detectMCPServers(env, plan.Project)
	}

	plan.Brave = opts.brave
	if !plan.Brave && ask {
		plan.Brave, err = menu.confirm(text(
			"¿Activar Brave Search? (experimental) Requiere API key (tarjeta; USD 5/mes de crédito ≈ 1 000 búsquedas)",
			"Enable Brave Search? (experimental) Requires an API key (card; USD 5/month credit ≈ 1,000 searches)"), false)
		if err != nil {
			return err
		}
	}
	if !plan.Brave {
		return nil
	}
	key := env.getenv(braveKeyID)
	if ask {
		if key, err = menu.askSecret(text("API key de Brave", "Brave API key")); err != nil {
			return err
		}
	}
	if key == "" {
		return usageError{fmt.Sprintf(text("Brave necesita una API key: define la variable de entorno %s", "Brave needs an API key: set the %s environment variable"), braveKeyID)}
	}
	plan.BraveKey = sensitive(key)
	return nil
}

// chooseProfiles pregunta qué perfiles de Claude Code usar si hay más de uno,
// todos marcados; con --yes se usan todos.
func chooseProfiles(menu *terminal, profiles []string, ask bool) ([]string, error) {
	if !ask || len(profiles) == 1 {
		return profiles, nil
	}
	marked := make([]int, len(profiles))
	for i := range profiles {
		marked[i] = i
	}
	choices, err := menu.chooseMany(menu.text("Perfiles de Claude Code", "Claude Code profiles"), profiles, marked, true)
	if err != nil {
		return nil, err
	}
	selected := make([]string, len(choices))
	for i, choice := range choices {
		selected[i] = profiles[choice]
	}
	return selected, nil
}

func askClients(menu *terminal, defaults []Client) ([]Client, error) {
	var marked []int
	for _, client := range defaults {
		marked = append(marked, indexOfClient(client.Name))
	}
	choices, err := menu.chooseMany(menu.text("Elige los clientes", "Choose the clients"), clientNames(), marked, true)
	if err != nil {
		return nil, err
	}
	selected := make([]Client, len(choices))
	for i, choice := range choices {
		selected[i] = clients[choice]
	}
	return selected, nil
}

// confirmPlan muestra el resumen y, salvo con --yes, pide confirmación.
func confirmPlan(plan Plan, menu terminal, yes bool) error {
	fmt.Fprint(menu.out, plan.summary())
	if yes {
		return nil
	}
	proceed, err := menu.confirm(plan.Lang.text("¿Continuar?", "Continue?"), true)
	if err != nil {
		return err
	}
	if !proceed {
		return installationCancelled(plan.Lang)
	}
	return nil
}

// resolveProject devuelve la ruta absoluta del proyecto (por defecto, el directorio actual).
func resolveProject(project string) (string, error) {
	if project == "" {
		project = "."
	}
	abs, err := filepath.Abs(project)
	if err != nil {
		return "", err
	}
	if info, err := os.Stat(abs); err != nil || !info.IsDir() {
		return "", usageError{fmt.Sprintf("el proyecto %q no es una carpeta existente", abs)}
	}
	return abs, nil
}
