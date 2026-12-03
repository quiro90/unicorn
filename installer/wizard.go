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
			choice, err := menu.explain(text(
				"Unicorn ayuda a tu agente de IA a gastar menos tokens: usa las herramientas de siempre\n"+
					"(rg, grep, cat, curl…) con unicorn delante y recibe solo lo relevante, ordenado y con tope.\n"+
					"Proyecto: solo esta carpeta. Usuario: todos tus proyectos.",
				"Unicorn helps your AI agent spend fewer tokens: it runs the usual tools\n"+
					"(rg, grep, cat, curl…) with unicorn in front and gets only what matters, ranked and capped.\n"+
					"Project: this folder only. User: all your projects.",
			)).choose(text("¿Dónde instalar?", "Where to install?"), scopes, 0)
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
			choice, err := menu.explain(text(
				"Skill: le enseña al agente a poner unicorn delante de sus comandos de terminal.\n"+
					"MCP: le da al agente una herramienta unicorn propia. Con ambos, el agente elige.",
				"Skill: teaches the agent to put unicorn in front of its terminal commands.\n"+
					"MCP: gives the agent its own unicorn tool. With both, the agent picks.",
			)).choose(text("¿Qué instalar?", "What to install?"), []string{
				text("Skill y MCP", "Skill and MCP"), "Skill", "MCP",
			}, 0)
			if err != nil {
				return Plan{}, err
			}
			plan.Skill, plan.MCP = choice != 2, choice != 1
		}
	}

	if plan.Engine == "" {
		// Propuesta: potion (liviano, solo corre con palabras conceptuales).
		plan.Engine = enginePotion
		if ask {
			choice, err := menu.explain(text(
				"Los embeddings encuentran código por su significado y no solo por palabras exactas\n"+
					"(\"autenticación\" también encuentra login). Corren local, en la CPU, sin nube.\n"+
					"potion ~32 MB · Qwen 639 MB · Ninguno: solo coincidencia de palabras.",
				"Embeddings find code by meaning, not just exact words\n"+
					"(\"authentication\" also finds login). They run locally on the CPU, no cloud.\n"+
					"potion ~32 MB · Qwen 639 MB · None: word matching only.",
			)).choose(text("Motor semántico", "Semantic engine"), []string{
				text("Qwen: mejores resultados, requiere un PC más potente", "Qwen: best results, needs a more powerful PC"),
				text("potion: rápido (recomendado)", "potion: fast (recommended)"),
				text("Ninguno: solo búsqueda léxica", "None: lexical search only"),
			}, 1)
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
		if plan.Rerank, err = menu.explain(text(
			"Un segundo modelo reordena los mejores resultados: más preciso, pero más lento.",
			"A second model reorders the top results: more precise, but slower.",
		)).confirm(text("¿Instalar también el reranker? (+639 MB)", "Also install the reranker? (+639 MB)"), false); err != nil {
			return Plan{}, err
		}
	}
	return plan, nil
}

// askSources decide si se activa Brave. Las fuentes web gratuitas no se preguntan: siempre
// están activas.
func askSources(plan *Plan, opts options, menu *terminal, env environment, ask bool) error {
	text := plan.Lang.text
	var err error
	plan.Brave = opts.brave
	if !plan.Brave && ask {
		plan.Brave, err = menu.explain(text(
			"Las fuentes web gratuitas (Wikipedia, Stack Overflow, GitHub, npm…) ya están activas.\n"+
				"Brave suma un buscador web general a unicorn web, para preguntas que esas fuentes no cubren.",
			"The free web sources (Wikipedia, Stack Overflow, GitHub, npm…) are always on.\n"+
				"Brave adds a general web search to unicorn web, for questions those sources don't cover.",
		)).confirm(text(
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
		if key, err = menu.explain(text(
			"Se crea en api-dashboard.search.brave.com. Se guarda solo en el almacén seguro del sistema,\n"+
				"nunca en archivos de configuración.",
			"Create one at api-dashboard.search.brave.com. It is stored only in the system's secure store,\n"+
				"never in config files.",
		)).askSecret(text("API key de Brave", "Brave API key")); err != nil {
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
	choices, err := menu.explain(menu.text(
		"Hay varias carpetas de configuración de Claude Code; unicorn se instala en las marcadas.",
		"There are several Claude Code config folders; unicorn is installed in the marked ones.",
	)).chooseMany(menu.text("Perfiles de Claude Code", "Claude Code profiles"), profiles, marked, true)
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
	choices, err := menu.explain(menu.text(
		"Los agentes que van a usar unicorn. Vienen marcados los que se detectaron en esta carpeta.",
		"The agents that will use unicorn. The ones found in this folder come marked.",
	)).chooseMany(menu.text("Elige los clientes", "Choose the clients"), clientNames(), marked, true)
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
