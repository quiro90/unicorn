package main

import (
	"errors"
	"fmt"
	"path/filepath"
	"slices"
	"strings"
)

// Sesiones Cloud: proveedores gratuitos que procesan la memoria de sesiones antes que el modelo
// local. Los modelos, los límites y las pausas los dice `unicorn memory sessions-cloud` (unicorn-core
// memory/sessions/cloud); acá están los textos de cada ficha, la clave (en el almacén seguro) y la
// sección [sessions_cloud] de unicorn.toml. Sus claves son otras que las de Servicios API, aunque el
// proveedor sea el mismo.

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

// SessionsCloudProvider es un proveedor como lo muestra la ventana.
type SessionsCloudProvider struct {
	Name   string `json:"name"`
	Label  string `json:"label"`
	Active bool   `json:"active"`
	// Missing es lo que falta para usarlo: "key", "account" o nada.
	Missing      string `json:"missing"`
	NeedsAccount bool   `json:"needsAccount"`
	Recommended  string `json:"recommended"`
	Alternative  string `json:"alternative"`
	Model        string `json:"model"`
	PauseReason  string `json:"pauseReason"`
	PauseUntil   int64  `json:"pauseUntil"`
	HelpES       string `json:"helpEs"`
	HelpEN       string `json:"helpEn"`
	QuotaES      string `json:"quotaEs"`
	QuotaEN      string `json:"quotaEn"`
	NoteES       string `json:"noteEs"`
	NoteEN       string `json:"noteEn"`
	KeyURL       string `json:"keyUrl"`
	LimitsURL    string `json:"limitsUrl"`
}

// SessionsCloud es el estado de la pestaña. Providers viene con los activos primero, en su orden.
type SessionsCloud struct {
	// SessionsOn: la memoria de sesiones está activa; sin ella la nube no procesa.
	SessionsOn bool   `json:"sessionsOn"`
	Enabled    bool   `json:"enabled"`
	Account    string `json:"account"`
	// LocalModel es el nombre del modelo local elegido (vacío si todavía no hay).
	LocalModel string                  `json:"localModel"`
	Providers  []SessionsCloudProvider `json:"providers"`
}

// SessionsCloudRequest es lo que la ventana guarda de un proveedor. Key vacía conserva la guardada;
// Alternative elige el otro modelo. Account y Alternative solo cuentan en Cloudflare.
type SessionsCloudRequest struct {
	Name        string `json:"name"`
	Key         string `json:"key"`
	Account     string `json:"account"`
	Alternative bool   `json:"alternative"`
}

// SessionsCloudCheck es cómo salió «Probar conexión» (failure es un código de penalty.rs).
type SessionsCloudCheck struct {
	OK      bool   `json:"ok"`
	MS      int64  `json:"ms"`
	Failure string `json:"failure"`
}

// cloudRow es una fila de `unicorn memory sessions-cloud` (cloud/mod.rs ProviderStatus).
type cloudRow struct {
	Name         string `json:"name"`
	Active       bool   `json:"active"`
	Missing      string `json:"missing"`
	NeedsAccount bool   `json:"needs_account"`
	Recommended  string `json:"recommended"`
	Alternative  string `json:"alternative"`
	Model        string `json:"model"`
	PauseReason  string `json:"pause_reason"`
	PauseUntil   int64  `json:"pause_until"`
}

func cloudProviderNamed(name string, lang language) (cloudProvider, error) {
	i := slices.IndexFunc(cloudProviders, func(p cloudProvider) bool { return p.name == name })
	if i < 0 {
		return cloudProvider{}, fmt.Errorf(lang.text("proveedor desconocido %q", "unknown provider %q"), name)
	}
	return cloudProviders[i], nil
}

// SessionsCloudStatus une lo que informa unicorn con la ficha de cada proveedor.
func (s *ManagerService) SessionsCloudStatus() (SessionsCloud, error) {
	var report struct {
		Enabled   bool       `json:"enabled"`
		Providers []cloudRow `json:"providers"`
	}
	if err := s.memoryJSON(&report, "sessions-cloud"); err != nil {
		return SessionsCloud{}, err
	}
	table, err := cloudConfig(s.env.home)
	if err != nil {
		return SessionsCloud{}, err
	}
	account, _ := table["cloudflare_account"].(string)
	sessions := readSessionsConfig(s.env.home)
	out := SessionsCloud{SessionsOn: sessions.enabled, Enabled: report.Enabled, Account: account}
	if m, ok := s.env.llama.catalog.modelAt(s.env.home, sessions.model); ok {
		out.LocalModel = m.Title
	} else if sessions.model != "" {
		out.LocalModel = filepath.Base(sessions.model)
	}
	for _, row := range report.Providers {
		p, err := cloudProviderNamed(row.Name, initialLanguage(s.env))
		if err != nil {
			return SessionsCloud{}, err
		}
		out.Providers = append(out.Providers, SessionsCloudProvider{
			Name: p.name, Label: p.label, Active: row.Active, Missing: row.Missing, NeedsAccount: row.NeedsAccount,
			Recommended: row.Recommended, Alternative: row.Alternative, Model: row.Model,
			PauseReason: row.PauseReason, PauseUntil: row.PauseUntil,
			HelpES: p.helpES, HelpEN: p.helpEN, QuotaES: p.quotaES, QuotaEN: p.quotaEN,
			NoteES: p.noteES, NoteEN: p.noteEN, KeyURL: p.keyURL, LimitsURL: p.limitsURL,
		})
	}
	return out, nil
}

// cloudEnabled dice si Sesiones Cloud está encendido en la configuración.
func cloudEnabled(home string) bool {
	table, _ := cloudConfig(home)
	on, _ := table["enabled"].(bool)
	return on
}

// cloudConfig lee [sessions_cloud]; vacía si no está.
func cloudConfig(home string) (map[string]any, error) {
	cfg, err := readTOML(unicornConfigPath(home))
	if err != nil {
		return nil, err
	}
	return section(cfg, "sessions_cloud"), nil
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

// SessionsCloudEnable enciende o apaga la nube; la ventana ya mostró el aviso de privacidad.
func (s *ManagerService) SessionsCloudEnable(on bool) error {
	if on {
		if err := s.requireSessions(); err != nil {
			return err
		}
	}
	return s.changeCloud(func(t map[string]any) { t["enabled"] = on })
}

// SessionsCloudSave guarda la clave y lo elegido de un proveedor, y lo deja activo si no le falta
// nada. Con una clave nueva se levanta su pausa.
func (s *ManagerService) SessionsCloudSave(req SessionsCloudRequest) error {
	if err := s.requireSessions(); err != nil {
		return err
	}
	lang := initialLanguage(s.env)
	p, err := cloudProviderNamed(req.Name, lang)
	if err != nil {
		return err
	}
	// primero lo que Rust puede rechazar: una cuenta mal escrita no deja una clave a medio guardar
	if p.name == cloudflareName {
		if err := s.changeCloud(func(t map[string]any) {
			setOrDelete(t, "cloudflare_account", strings.TrimSpace(req.Account))
			model := ""
			if req.Alternative {
				model = cloudflareAlternative
			}
			setOrDelete(t, "cloudflare_model", model)
		}); err != nil {
			return err
		}
	}
	if key := strings.TrimSpace(req.Key); key != "" {
		if err := storeKey(p.keyID, key); err != nil {
			return fmt.Errorf(lang.text("no se pudo guardar la clave de %s en el almacén seguro: %w", "could not save the key for %s in the secure store: %w"), p.label, err)
		}
		// si falla, la pausa vence sola
		_ = s.memoryJSON(nil, "sessions-cloud-resume", "--provider", p.name)
	}
	return s.SessionsCloudSetActive(p.name, true)
}

// SessionsCloudSetActive suma un proveedor al final de los activos o lo saca; su clave queda.
func (s *ManagerService) SessionsCloudSetActive(name string, active bool) error {
	lang := initialLanguage(s.env)
	p, err := cloudProviderNamed(name, lang)
	if err != nil {
		return err
	}
	if active {
		if err := s.requireSessions(); err != nil {
			return err
		}
		status, err := s.SessionsCloudStatus()
		if err != nil {
			return err
		}
		i := slices.IndexFunc(status.Providers, func(q SessionsCloudProvider) bool { return q.Name == name })
		if i < 0 || status.Providers[i].Missing != "" {
			return fmt.Errorf(lang.text("a %s le falta la clave o la cuenta", "%s is missing its key or account"), p.label)
		}
	}
	return s.changeCloud(func(t map[string]any) {
		names := slices.DeleteFunc(cloudOrder(t), func(n string) bool { return n == name && !active })
		if active && !slices.Contains(names, name) {
			names = append(names, name)
		}
		t["providers"] = names
	})
}

// SessionsCloudOrder cambia el orden de los activos: tiene que traer a los mismos.
func (s *ManagerService) SessionsCloudOrder(names []string) error {
	table, err := cloudConfig(s.env.home)
	if err != nil {
		return err
	}
	current := slices.Sorted(slices.Values(cloudOrder(table)))
	if !slices.Equal(current, slices.Sorted(slices.Values(names))) {
		return errors.New(initialLanguage(s.env).text("los proveedores activos cambiaron: recargá la página", "the active providers changed: reload the page"))
	}
	return s.changeCloud(func(t map[string]any) { t["providers"] = names })
}

// SessionsCloudRemoveKey borra la clave de un proveedor y lo desactiva. Si el almacén no responde,
// no cambia nada.
func (s *ManagerService) SessionsCloudRemoveKey(name string) error {
	p, err := cloudProviderNamed(name, initialLanguage(s.env))
	if err != nil {
		return err
	}
	if err := deleteKey(p.keyID, initialLanguage(s.env)); err != nil {
		return err
	}
	return s.SessionsCloudSetActive(name, false)
}

// SessionsCloudTest hace un pedido real con un texto fijo, nunca una conversación.
func (s *ManagerService) SessionsCloudTest(name string) (SessionsCloudCheck, error) {
	var check SessionsCloudCheck
	if _, err := cloudProviderNamed(name, initialLanguage(s.env)); err != nil {
		return check, err
	}
	// una respuesta que ya empezó puede tardar dos minutos: más que un comando corto
	out, err := s.env.cli.long(s.env.home, "memory", "sessions-cloud-test", "--provider", name)
	if err != nil {
		return check, err
	}
	return check, decodeJSON(out, &check)
}

// requireSessions frena lo que activa la nube sin la memoria de sesiones: no alcanza con que la
// ventana lo deshabilite.
func (s *ManagerService) requireSessions() error {
	if readSessionsConfig(s.env.home).enabled {
		return nil
	}
	return sessionsOffError(initialLanguage(s.env))
}

// changeCloud cambia [sessions_cloud] y lo guarda solo si Rust lo valida.
func (s *ManagerService) changeCloud(change func(t map[string]any)) error {
	path := unicornConfigPath(s.env.home)
	cfg, err := readTOML(path)
	if err != nil {
		return err
	}
	change(section(cfg, "sessions_cloud"))
	return writeChecked(s.env, path, "settings", cfg)
}

// cloudOrder son los activos de [sessions_cloud], en su orden.
func cloudOrder(t map[string]any) []string {
	items, _ := t["providers"].([]any)
	names := []string{}
	for _, item := range items {
		if name, ok := item.(string); ok {
			names = append(names, name)
		}
	}
	return names
}

func setOrDelete(t map[string]any, key, value string) {
	if value == "" {
		delete(t, key)
	} else {
		t[key] = value
	}
}
