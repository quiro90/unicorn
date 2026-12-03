package main

import (
	"fmt"
	"slices"
)

// buildPlan completa el Plan: usa los flags que se pasaron y, para el resto,
// pregunta (asistente) o toma el valor por defecto (--yes).
func buildPlan(opts options, menu *terminal, env environment) (Plan, error) {
	ask := !opts.yes
	plan := Plan{Lang: opts.lang, Clients: opts.clients, NoPath: opts.noPath}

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

	plan.Modify = installedBefore(env)
	if plan.Modify && ask {
		choice, err := menu.explain(text(
			"Unicorn ya está instalado para este usuario. Podés cambiar los clientes, los perfiles\n"+
				"y las API (lo que no toques queda igual), o quitar todo.",
			"Unicorn is already installed for this user. You can change the clients, profiles\n"+
				"and APIs (what you don't touch stays the same), or remove everything.",
		)).choose(text("¿Qué hacemos?", "What now?"), []string{
			text("Modificar", "Modify"),
			text("Desinstalar todo", "Uninstall everything"),
		}, 0)
		if err != nil {
			return Plan{}, err
		}
		if choice == 1 {
			return Plan{Lang: plan.Lang, Uninstall: true}, nil
		}
	}

	if plan.Clients == nil {
		plan.Clients = registeredClients(env)
		if len(plan.Clients) == 0 {
			plan.Clients = defaultClients(env.userHome)
		}
		if ask {
			var err error
			if plan.Clients, err = askClients(menu, plan.Clients); err != nil {
				return Plan{}, err
			}
		}
	}
	has := func(name string) bool {
		return slices.ContainsFunc(plan.Clients, func(client Client) bool { return client.Name == name })
	}
	var err error
	if has(claudeCodeName) {
		if plan.ClaudeProfiles, err = chooseProfiles(menu, "Claude Code", env.claudeProfiles(), ask); err != nil {
			return Plan{}, err
		}
	}
	if has(codexName) {
		if plan.CodexProfiles, err = chooseProfiles(menu, "Codex", env.codexProfiles(), ask); err != nil {
			return Plan{}, err
		}
	}
	if err := askProviders(&plan, opts, menu, env, ask); err != nil {
		return Plan{}, err
	}
	return plan, nil
}

// askProviders elige las API de cada etapa y pide sus claves. En una modificación vienen
// marcadas las que ya estaban y Enter conserva su clave.
func askProviders(plan *Plan, opts options, menu *terminal, env environment, ask bool) error {
	text := plan.Lang.text
	current := storedProviders()
	notes := map[stage]string{
		stageAnswer: text(
			"API inteligentes: responden la pregunta con fuentes; se prueba una por vez, en orden.\n"+
				"El uso gratuito depende de los términos de cada proveedor. Algunos ofrecen un cupo limitado\n"+
				"que puede renovarse. Si te interesa, revisá las condiciones y activalo en tu cuenta.\n"+
				"La disponibilidad y el funcionamiento dependen del proveedor.",
			"Smart APIs: they answer the question with sources; one is tried at a time, in order.\n"+
				"Free use depends on each provider's terms. Some offer a limited quota that may renew.\n"+
				"If you are interested, check the conditions and enable it in your account.\n"+
				"Availability and operation depend on the provider."),
		stageSearch: text(
			"El buscador propio de unicorn (DuckDuckGo, Wikipedia, Stack Overflow, Hacker News) ya está\n"+
				"activo y no necesita nada. Estos motores de pago se suman a él, uno por vez.",
			"Unicorn's own search (DuckDuckGo, Wikipedia, Stack Overflow, Hacker News) is always on and\n"+
				"needs nothing. These paid engines are added to it, one at a time."),
	}
	titles := map[stage]string{
		stageAnswer: text("API inteligentes (opcional)", "Smart APIs (optional)"),
		stageSearch: text("Motores de búsqueda de pago (opcional)", "Paid search engines (optional)"),
	}
	for _, s := range []stage{stageAnswer, stageSearch} {
		options := providersOf(s)
		selected := opts.answers
		if s == stageSearch {
			selected = opts.search
		}
		if selected == nil {
			// sin flag: lo que ya estaba configurado
			selected = []provider{}
			for _, p := range options {
				if current[p.name] {
					selected = append(selected, p)
				}
			}
			if ask {
				var labels []string
				var marked []int
				for i, p := range options {
					labels = append(labels, p.label)
					if slices.ContainsFunc(selected, func(q provider) bool { return q.name == p.name }) {
						marked = append(marked, i)
					}
				}
				choices, err := menu.explain(notes[s]).chooseMany(titles[s], labels, marked, false)
				if err != nil {
					return err
				}
				selected = selected[:0]
				for _, i := range choices {
					selected = append(selected, options[i])
				}
			}
		}
		for _, p := range selected {
			c, ok, err := askKey(p, plan, current[p.name], menu, env, ask)
			if err != nil {
				return err
			}
			if ok {
				plan.Providers = append(plan.Providers, c)
			}
		}
	}
	return nil
}

// askKey pide la clave de p. Enter conserva la que ya está guardada o reutiliza la de la otra
// etapa de la misma cuenta (se copia bajo el id de p); sin ninguna, confirma omitirlo. Con --yes
// la clave sale de la variable de entorno p.keyID (o se conserva la guardada).
func askKey(p provider, plan *Plan, stored bool, menu *terminal, env environment, ask bool) (choice, bool, error) {
	text := plan.Lang.text
	var sibling *choice
	for i := range plan.Providers {
		if p.account != "" && plan.Providers[i].provider.account == p.account {
			sibling = &plan.Providers[i]
		}
	}
	fallback := func() (choice, bool) {
		if stored {
			return choice{provider: p}, true
		}
		if sibling != nil {
			key := sibling.key
			if key == "" {
				key = sensitive(readKey(sibling.provider.keyID))
			}
			if key != "" {
				return choice{provider: p, key: key}, true
			}
		}
		return choice{}, false
	}
	if !ask {
		if key := env.getenv(p.keyID); key != "" {
			return choice{provider: p, key: sensitive(key)}, true, nil
		}
		if c, ok := fallback(); ok {
			return c, true, nil
		}
		return choice{}, false, usageError{fmt.Sprintf(text(
			"%s necesita su clave: define la variable de entorno %s",
			"%s needs its key: set the %s environment variable"), p.label, p.keyID)}
	}
	label := fmt.Sprintf(text("Clave de %s", "%s key"), p.label)
	switch {
	case stored:
		label += text(" (Enter conserva la actual)", " (Enter keeps the current one)")
	case sibling != nil:
		label += fmt.Sprintf(text(" (Enter reutiliza la de %s)", " (Enter reuses the %s one)"), sibling.provider.label)
	}
	for {
		key, err := menu.explain(p.help(plan.Lang)).askSecret(label)
		if err != nil {
			return choice{}, false, err
		}
		if key != "" {
			return choice{provider: p, key: sensitive(key)}, true, nil
		}
		if c, ok := fallback(); ok {
			return c, true, nil
		}
		skip, err := menu.confirm(fmt.Sprintf(text("Sin clave no se activa %s. ¿Omitirlo?", "Without a key %s stays off. Skip it?"), p.label), true)
		if err != nil {
			return choice{}, false, err
		}
		if skip {
			return choice{}, false, nil
		}
	}
}

// chooseProfiles pregunta qué perfiles usar si hay más de uno, todos marcados; con --yes se
// usan todos.
func chooseProfiles(menu *terminal, client string, profiles []string, ask bool) ([]string, error) {
	if !ask || len(profiles) == 1 {
		return profiles, nil
	}
	marked := make([]int, len(profiles))
	for i := range profiles {
		marked[i] = i
	}
	choices, err := menu.explain(fmt.Sprintf(menu.text(
		"Hay varias carpetas de configuración de %s; unicorn se instala en las marcadas.",
		"There are several %s config folders; unicorn is installed in the marked ones.",
	), client)).chooseMany(fmt.Sprintf(menu.text("Perfiles de %s", "%s profiles"), client), profiles, marked, true)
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
		"Unicorn ayuda a tu agente de IA a gastar menos tokens: usa las herramientas de siempre\n"+
			"(rg, grep, cat, curl, búsqueda web…) con unicorn delante y recibe solo lo relevante.\n"+
			"Todos reciben la skill; los que lo permiten, también un hook (unicorn va delante solo).",
		"Unicorn helps your AI agent spend fewer tokens: it runs the usual tools\n"+
			"(rg, grep, cat, curl, web search…) with unicorn in front and gets only what matters.\n"+
			"All get the skill; those that allow it also get a hook (unicorn goes in front on its own).",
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
