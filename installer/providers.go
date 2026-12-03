package main

import (
	"fmt"
	"slices"
	"strings"
)

// stage es la etapa del instalador en la que se elige un proveedor.
type stage int

const (
	// stageAnswer son las API inteligentes: responden con texto y citas (unicorn-core
	// sources/answers.rs), de a una y en este orden.
	stageAnswer stage = iota
	// stageSearch son los motores de búsqueda de pago del WSM (sources/web), de a uno.
	stageSearch
)

// provider es una API que unicorn usa si el usuario pone su clave. name es su nombre en
// unicorn-core y keyID, el id por defecto con el que unicorn busca su clave en el almacén
// seguro (o la variable de entorno que la reemplaza); cada proveedor tiene el suyo.
type provider struct {
	name  string
	keyID string
	label string
	stage stage
	// account agrupa los proveedores de una misma cuenta (Brave, Perplexity): la clave de una
	// etapa se puede reutilizar (copiar) en la otra con Enter.
	account string
	helpES  string
	helpEN  string
	url     string
}

// providers en el orden en que se muestran (y, dentro de cada etapa, en que se prueban).
var providers = []provider{
	{
		name: "brave-answers", keyID: "UNICORN_KEY_BRAVE_ANSWERS", label: "Brave Answers", stage: stageAnswer, account: "brave",
		helpES: "Activá el plan Answers (de IA) y generá la clave en el panel. Brave suele dar crédito mensual limitado y pide tarjeta.",
		helpEN: "Enable the Answers (AI) plan and create the key in the dashboard. Brave usually gives limited monthly credit and asks for a card.",
		url:    "https://api-dashboard.search.brave.com/app/keys",
	},
	{
		name: "gemini", keyID: "UNICORN_KEY_GEMINI", label: "Google Gemini", stage: stageAnswer,
		helpES: "Creá una clave de tu proyecto en Google AI Studio. Algunos modelos incluyen búsqueda con Google dentro del cupo gratuito.",
		helpEN: "Create a key for your project in Google AI Studio. Some models include Google Search within the free quota.",
		url:    "https://aistudio.google.com/apikey",
	},
	{
		name: "perplexity", keyID: "UNICORN_KEY_PERPLEXITY", label: "Perplexity", stage: stageAnswer, account: "perplexity",
		helpES: "Generá una clave de API en la consola. El uso depende del saldo y las tarifas de la cuenta.",
		helpEN: "Create an API key in the console. Usage depends on the account balance and pricing.",
		url:    "https://console.perplexity.ai/project/keys",
	},
	{
		name: "openai", keyID: "UNICORN_KEY_OPENAI", label: "OpenAI", stage: stageAnswer,
		helpES: "Creá una clave de proyecto en API Keys. La búsqueda web se factura en la cuenta de API.",
		helpEN: "Create a project key in API Keys. Web search is billed to the API account.",
		url:    "https://platform.openai.com/api-keys",
	},
	{
		name: "grok", keyID: "UNICORN_KEY_GROK", label: "Grok (xAI)", stage: stageAnswer,
		helpES: "Entrá a la consola y creá una clave para tu equipo. La búsqueda y los tokens dependen de la facturación.",
		helpEN: "Open the console and create a key for your team. Search and tokens depend on billing.",
		url:    "https://console.x.ai/",
	},
	{
		name: "brave", keyID: "UNICORN_KEY_BRAVE", label: "Brave Search", stage: stageSearch, account: "brave",
		helpES: "Activá el plan Search y generá la clave en el panel (puede ser otra suscripción que la de Answers).",
		helpEN: "Enable the Search plan and create the key in the dashboard (it may be a different subscription than Answers).",
		url:    "https://api-dashboard.search.brave.com/app/keys",
	},
	{
		name: "perplexity-search", keyID: "UNICORN_KEY_PERPLEXITY_SEARCH", label: "Perplexity Search", stage: stageSearch, account: "perplexity",
		helpES: "La misma clave de Perplexity sirve para la búsqueda.",
		helpEN: "The same Perplexity key works for search.",
		url:    "https://console.perplexity.ai/project/keys",
	},
}

// freeEngines son los motores del WSM que no necesitan nada (unicorn-core sources/web).
var freeEngines = []string{"DuckDuckGo", "Wikipedia", "Stack Overflow", "Hacker News"}

func (p provider) help(lang language) string {
	return lang.text(p.helpES, p.helpEN) + "\n" + p.url
}

// providersOf son los proveedores de una etapa, en orden.
func providersOf(s stage) []provider {
	var out []provider
	for _, p := range providers {
		if p.stage == s {
			out = append(out, p)
		}
	}
	return out
}

func providerNamed(name string) (provider, bool) {
	i := slices.IndexFunc(providers, func(p provider) bool { return p.name == name })
	if i < 0 {
		return provider{}, false
	}
	return providers[i], true
}

// parseProviders resuelve una lista separada por comas de nombres de una etapa.
func parseProviders(value string, s stage) ([]provider, error) {
	var names []string
	for _, p := range providersOf(s) {
		names = append(names, p.name)
	}
	out := []provider{}
	for name := range strings.SplitSeq(value, ",") {
		name = strings.ToLower(strings.TrimSpace(name))
		if name == "" {
			continue
		}
		p, ok := providerNamed(name)
		if !ok || p.stage != s {
			return nil, fmt.Errorf("proveedor desconocido %q (opciones: %s)", name, strings.Join(names, ", "))
		}
		if !slices.ContainsFunc(out, func(q provider) bool { return q.name == p.name }) {
			out = append(out, p)
		}
	}
	return out, nil
}

// choice es un proveedor elegido: key va al almacén bajo provider.keyID (reutilizar la clave de
// la otra etapa de la misma cuenta es copiarla). key vacío es conservar la que ya está guardada.
type choice struct {
	provider provider
	key      sensitive
}
