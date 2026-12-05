package main

import (
	"errors"
	"fmt"
	"slices"
)

// Plan es lo que la ventana pide instalar o modificar. Todo se instala para el usuario actual
// (~/.unicorn, sus clientes y su almacén seguro); los pasos de instalación lo reciben sin
// modificarlo. Cada cliente recibe la skill y, si lo soporta, el hook.
type Plan struct {
	Lang    language
	Clients []Client
	// ClaudeProfiles y CodexProfiles son las carpetas de configuración elegidas de esos
	// clientes (~/.claude, ~/.claude-personal…).
	ClaudeProfiles []string
	CodexProfiles  []string
	// Providers son las API elegidas, con su clave (que solo va al almacén seguro).
	Providers []choice
	// AddPath agrega <home>/bin al PATH del usuario; en falso no se toca (quitarlo es aparte).
	AddPath bool
	// Shortcut crea el acceso directo al manager; en falso no se toca.
	Shortcut bool
	// Modify indica que ya había una instalación (solo cambia lo que se informa).
	Modify bool
}

// sensitive es un valor que nunca debe mostrarse: ni en logs ni al imprimir el plan.
type sensitive string

func (sensitive) String() string   { return "***" }
func (sensitive) GoString() string { return `"***"` }

// profiles son las carpetas de configuración elegidas de los clientes que tienen varias.
type profiles struct{ claude, codex []string }

func (plan Plan) profiles() profiles { return profiles{plan.ClaudeProfiles, plan.CodexProfiles} }

// newPlan valida lo pedido en la ventana contra lo que hay en el equipo y arma el Plan.
func newPlan(req ApplyRequest, env environment, lang language) (Plan, error) {
	plan := Plan{Lang: lang, AddPath: req.AddPath, Shortcut: req.Shortcut, Modify: installedBefore(env)}
	for _, name := range req.Clients {
		i := indexOfClient(name)
		if i < 0 {
			return Plan{}, fmt.Errorf(lang.text("cliente desconocido %q", "unknown client %q"), name)
		}
		plan.Clients = append(plan.Clients, clients[i])
	}
	has := func(name string) bool { return slices.Contains(req.Clients, name) }
	var err error
	if has(claudeCodeName) {
		if plan.ClaudeProfiles, err = knownProfiles(req.ClaudeProfiles, env.claudeProfiles(), lang); err != nil {
			return Plan{}, err
		}
	}
	if has(codexName) {
		if plan.CodexProfiles, err = knownProfiles(req.CodexProfiles, env.codexProfiles(), lang); err != nil {
			return Plan{}, err
		}
	}
	plan.Providers, err = resolveProviders(req.Providers, readKey, lang)
	return plan, err
}

// knownProfiles exige que cada perfil pedido sea uno detectado: la ventana no escribe en
// carpetas arbitrarias.
func knownProfiles(requested, found []string, lang language) ([]string, error) {
	if len(requested) == 0 {
		return nil, errors.New(lang.text("elegí al menos un perfil", "choose at least one profile"))
	}
	for _, p := range requested {
		if !slices.Contains(found, p) {
			return nil, fmt.Errorf(lang.text("perfil desconocido %q", "unknown profile %q"), p)
		}
	}
	return requested, nil
}
