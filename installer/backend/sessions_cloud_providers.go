package main

import (
	"fmt"
	"slices"
)

// Fichas de los proveedores de Sesiones Cloud: textos, enlaces e id de la clave. Los modelos, los
// límites y las pausas los dice Unicorn (cloud/catalog.rs).

// Lo que es solo de Cloudflare: pide una cuenta y ofrece dos modelos (cloud/catalog.rs).
const (
	cloudflareName        = "cloudflare"
	cloudflareAlternative = "gpt-oss"
)

// cloudProvider es la ficha de un proveedor. El cupo es una referencia: puede cambiar, y limitsURL
// lleva al dato oficial.
type cloudProvider struct {
	name, keyID, label string
	helpES, helpEN     string
	quotaES, quotaEN   string
	// Aviso propio del proveedor sobre los datos; vacío si no agrega nada al general.
	noteES, noteEN    string
	keyURL, limitsURL string
}

var cloudProviders = []cloudProvider{
	{
		name: cloudflareName, keyID: "UNICORN_KEY_SESSIONS_CLOUDFLARE", label: "Cloudflare Workers AI",
		helpES:  "Creá un token con permiso de Workers AI (Lectura y Edición) y copiá el Account ID del panel de Workers AI.",
		helpEN:  "Create a token with the Workers AI permission (Read and Edit) and copy the Account ID from the Workers AI dashboard.",
		quotaES: "10.000 neuronas por día: unos 150 bloques con Gemma",
		quotaEN: "10,000 neurons a day: about 150 blocks with Gemma",
		keyURL:  "https://dash.cloudflare.com/profile/api-tokens", limitsURL: "https://developers.cloudflare.com/workers-ai/platform/pricing/",
	},
	{
		name: "groq", keyID: "UNICORN_KEY_SESSIONS_GROQ", label: "Groq",
		helpES:  "Creá una clave en la consola. Usá el plan Free.",
		helpEN:  "Create a key in the console. Use the Free plan.",
		quotaES: "200.000 tokens por día y 8.000 por minuto: unos 26 bloques",
		quotaEN: "200,000 tokens a day and 8,000 a minute: about 26 blocks",
		keyURL:  "https://console.groq.com/keys", limitsURL: "https://console.groq.com/docs/rate-limits",
	},
	{
		name: "zai", keyID: "UNICORN_KEY_SESSIONS_ZAI", label: "Z.AI",
		helpES:  "Creá una cuenta y generá una clave de API. El modelo que se usa es gratuito.",
		helpEN:  "Create an account and generate an API key. The model in use is free.",
		quotaES: "Modelo gratuito; el proveedor no publica sus límites",
		quotaEN: "Free model; the provider does not publish its limits",
		keyURL:  "https://z.ai/manage-apikey/apikey-list", limitsURL: "https://docs.z.ai/guides/overview/pricing",
	},
	{
		name: "google", keyID: "UNICORN_KEY_SESSIONS_GOOGLE", label: "Google AI Studio",
		helpES:  "Creá una clave de tu proyecto en Google AI Studio.",
		helpEN:  "Create a key for your project in Google AI Studio.",
		quotaES: "Gemma es gratuito; tus límites se ven en AI Studio",
		quotaEN: "Gemma is free; AI Studio shows your limits",
		noteES:  "En el plan gratuito, Google puede usar el contenido para mejorar sus productos y personas pueden leerlo. Pide no enviar datos sensibles.",
		noteEN:  "On the free plan, Google may use the content to improve its products and people may read it. It asks not to send sensitive data.",
		keyURL:  "https://aistudio.google.com/apikey", limitsURL: "https://ai.google.dev/gemini-api/docs/rate-limits",
	},
	{
		name: "openrouter", keyID: "UNICORN_KEY_SESSIONS_OPENROUTER", label: "OpenRouter",
		helpES:  "Creá una clave. Unicorn usa solo la variante gratuita del modelo.",
		helpEN:  "Create a key. Unicorn only uses the free variant of the model.",
		quotaES: "50 pedidos por día (1.000 si compraste 10 créditos)",
		quotaEN: "50 requests a day (1,000 if you bought 10 credits)",
		noteES:  "El modelo gratuito lo sirve Google AI Studio, que puede usar el contenido para mejorar sus productos.",
		noteEN:  "The free model is served by Google AI Studio, which may use the content to improve its products.",
		keyURL:  "https://openrouter.ai/settings/keys", limitsURL: "https://openrouter.ai/docs/api-reference/limits",
	},
	{
		name: "nvidia", keyID: "UNICORN_KEY_SESSIONS_NVIDIA", label: "NVIDIA",
		helpES:  "Entrá con una cuenta de desarrollador y generá una clave.",
		helpEN:  "Sign in with a developer account and generate a key.",
		quotaES: "Gratis para prototipos; el límite varía",
		quotaEN: "Free for prototyping; the limit varies",
		noteES:  "Es un servicio de prueba: registra el uso y pide no enviar datos personales ni confidenciales.",
		noteEN:  "It is a trial service: it logs usage and asks not to send personal or confidential data.",
		keyURL:  "https://build.nvidia.com/settings/api-keys", limitsURL: "https://build.nvidia.com/nvidia/nemotron-3.5-lightning-30b-a3b",
	},
}

func cloudProviderNamed(name string, lang language) (cloudProvider, error) {
	i := slices.IndexFunc(cloudProviders, func(p cloudProvider) bool { return p.name == name })
	if i < 0 {
		return cloudProvider{}, fmt.Errorf(lang.text("proveedor desconocido %q", "unknown provider %q"), name)
	}
	return cloudProviders[i], nil
}

// labelEngines cambia, en los bloques de una corrida, el nombre de cada proveedor por el que se muestra.
func labelEngines(engines map[string]int) {
	for _, p := range cloudProviders {
		if blocks, ok := engines[p.name]; ok {
			delete(engines, p.name)
			engines[p.label] = blocks
		}
	}
}
