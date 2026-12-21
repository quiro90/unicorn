package main

import (
	"errors"
	"fmt"
	"slices"
)

// Plan es lo que la ventana pide instalar o modificar. Todo se instala para el usuario actual
// (~/.unicorn y sus clientes); los pasos de instalación lo reciben sin modificarlo. Cada cliente
// recibe la skill y, si lo soporta, el hook.
type Plan struct {
	Lang    language
	Clients []Client
	// Profiles son las carpetas de configuración elegidas de cada cliente con perfiles.
	Profiles chosenProfiles
	// Modify indica que ya había una instalación (solo cambia lo que se informa).
	Modify bool
	// Shortcuts son los accesos directos al Manager instalado que se crean.
	Shortcuts Shortcuts
}

// newPlan valida lo pedido en la ventana contra lo que hay en el equipo y arma el Plan.
func newPlan(req ApplyRequest, env environment, lang language) (Plan, error) {
	plan := Plan{Lang: lang, Modify: installationComplete(env), Profiles: chosenProfiles{}, Shortcuts: req.Shortcuts}
	for _, name := range req.Clients {
		i := indexOfClient(name)
		if i < 0 {
			return Plan{}, fmt.Errorf(lang.text("cliente desconocido %q", "unknown client %q"), name)
		}
		client := clients[i]
		plan.Clients = append(plan.Clients, client)
		// los perfiles pedidos para un cliente no elegido se ignoran
		if client.profiles != nil {
			chosen, err := knownProfiles(req.Profiles[client.Name], client.profiles(env), lang)
			if err != nil {
				return Plan{}, err
			}
			plan.Profiles[client.Name] = chosen
		}
	}
	return plan, nil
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
