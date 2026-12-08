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
	// etapa se puede reutilizar (copiar) en la otra sin escribirla de nuevo.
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
		name: "tavily", keyID: "UNICORN_KEY_TAVILY", label: "Tavily", stage: stageSearch,
		helpES: "Creá una cuenta y copiá la clave del panel. Trae 1.000 búsquedas gratis por mes, sin tarjeta.",
		helpEN: "Create an account and copy the key from the dashboard. It includes 1,000 free searches a month, no card needed.",
		url:    "https://app.tavily.com/home",
	},
	{
		name: "exa", keyID: "UNICORN_KEY_EXA", label: "Exa", stage: stageSearch,
		helpES: "Creá una cuenta y generá la clave en el panel. Trae crédito gratis cada mes, sin tarjeta.",
		helpEN: "Create an account and generate the key in the dashboard. It includes free credit every month, no card needed.",
		url:    "https://dashboard.exa.ai/api-keys",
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

// choice es un proveedor elegido: key va al almacén bajo provider.keyID (reutilizar la clave de
// la otra etapa de la misma cuenta es copiarla). key vacío es conservar la que ya está guardada.
// model y url van a apis.toml; vacíos, lo recomendado.
type choice struct {
	provider provider
	key      sensitive
	model    string
	url      string
}

// ProviderRequest es un proveedor marcado en la ventana. Key vacía conserva la clave guardada o
// reutiliza la fuente indicada en ReuseFrom, dentro de la misma cuenta. Model y URL vacíos son lo recomendado.
type ProviderRequest struct {
	Name      string `json:"name"`
	ReuseFrom string `json:"reuseFrom"`
	Key       string `json:"key"`
	Model     string `json:"model"`
	URL       string `json:"url"`
}

// resolveProviders convierte lo marcado en la ventana en las elecciones del plan, en el orden
// de providers. stored lee la clave guardada bajo un id ("" si no hay). Un proveedor sin clave
// nueva, sin guardada y sin otra de su cuenta es un error: sin clave no funciona.
func resolveProviders(requested []ProviderRequest, stored func(id string) (string, error), lang language) ([]choice, error) {
	keys := map[string]string{}
	picked := map[string]ProviderRequest{}
	for _, r := range requested {
		if _, ok := providerNamed(r.Name); !ok {
			return nil, fmt.Errorf(lang.text("proveedor desconocido %q", "unknown provider %q"), r.Name)
		}
		keys[r.Name] = strings.TrimSpace(r.Key)
		picked[r.Name] = r
	}
	// Solo se copia la credencial de la cuenta que la persona eligió expresamente.
	accountKey := func(p provider, source string) (string, error) {
		q, ok := providerNamed(source)
		if !ok || q.name == p.name || q.account == "" || q.account != p.account {
			return "", nil
		}
		if key := keys[q.name]; key != "" {
			return key, nil
		}
		return stored(q.keyID)
	}
	var out []choice
	for _, p := range providers {
		key, ok := keys[p.name]
		if !ok {
			continue
		}
		c := choice{provider: p, model: strings.TrimSpace(picked[p.name].Model), url: strings.TrimSpace(picked[p.name].URL)}
		saved, err := stored(p.keyID)
		if err != nil {
			return nil, storeError(err, lang)
		}
		switch {
		case key != "":
			c.key = sensitive(key)
		case saved != "":
		case picked[p.name].ReuseFrom != "":
			reused, err := accountKey(p, picked[p.name].ReuseFrom)
			if err != nil {
				return nil, storeError(err, lang)
			}
			if reused == "" {
				return nil, fmt.Errorf(lang.text("la clave elegida para %s no está disponible", "the key selected for %s is unavailable"), p.label)
			}
			c.key = sensitive(reused)
		default:
			return nil, fmt.Errorf(lang.text("%s necesita su clave", "%s needs its key"), p.label)
		}
		out = append(out, c)
	}
	return out, nil
}

// storeError explica que el almacén seguro no respondió (el detalle del sistema va al final).
func storeError(err error, lang language) error {
	return fmt.Errorf(lang.text("no se pudo leer el almacén seguro: %w", "could not read the secure store: %w"), err)
}
