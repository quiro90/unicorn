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
	// Profiles son las carpetas de configuración elegidas de cada cliente con perfiles.
	Profiles chosenProfiles
	// Providers son las API elegidas, con su clave (que solo va al almacén seguro).
	Providers []choice
	// Remove son los proveedores que la persona quitó: solo sus claves se borran.
	Remove []provider
	// Modify indica que ya había una instalación (solo cambia lo que se informa).
	Modify bool
	// Shortcuts son los accesos directos al Manager instalado que se crean.
	Shortcuts Shortcuts
}

// sensitive es un valor que nunca debe mostrarse: ni en logs ni al imprimir el plan.
type sensitive string

func (sensitive) String() string   { return "***" }
func (sensitive) GoString() string { return `"***"` }

// newPlan valida lo pedido en la ventana contra lo que hay en el equipo y arma el Plan.
func newPlan(req ApplyRequest, env environment, lang language) (Plan, error) {
	plan := Plan{Lang: lang, Modify: installationComplete(env), Profiles: chosenProfiles{}, Shortcuts: req.Shortcuts}
	// Con una instalación hecha, un almacén que no responde frena todo: no se sabría qué
	// proveedores siguen configurados y apis.toml se reescribiría sin ellos.
	if plan.Modify {
		if _, err := storedProviders(); err != nil {
			return Plan{}, storeError(err, lang)
		}
	}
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
	var err error
	if plan.Providers, err = resolveProviders(req.Providers, readKey, lang); err != nil {
		return Plan{}, err
	}
	plan.Remove, err = removedProviders(req.Remove, req.Providers, lang)
	return plan, err
}

// removedProviders valida los proveedores que la ventana pide quitar: conocidos y no elegidos a
// la vez.
func removedProviders(names []string, chosen []ProviderRequest, lang language) ([]provider, error) {
	var out []provider
	for _, name := range names {
		p, ok := providerNamed(name)
		if !ok {
			return nil, fmt.Errorf(lang.text("proveedor desconocido %q", "unknown provider %q"), name)
		}
		if slices.ContainsFunc(chosen, func(r ProviderRequest) bool { return r.Name == name }) {
			return nil, fmt.Errorf(lang.text("%s está elegido y a la vez se pide quitarlo", "%s is both chosen and asked to be removed"), p.label)
		}
		out = append(out, p)
	}
	return out, nil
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
