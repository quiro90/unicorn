package main

import "strings"

// language es el idioma de lo que lee la persona en el manager y en `unicorn stats`
// ([ui] language de unicorn.toml). La IA siempre lee inglés.
type language string

const (
	spanish language = "es"
	english language = "en"
)

func (lang language) text(es, en string) string {
	if lang == english {
		return en
	}
	return es
}

// parseLanguage acepta "es" o "en"; cualquier otro valor es inglés.
func parseLanguage(value string) language {
	if strings.HasPrefix(strings.ToLower(value), "es") {
		return spanish
	}
	return english
}

// initialLanguage es el idioma guardado en unicorn.toml o, sin instalación, el del sistema.
func initialLanguage(env environment) language {
	if cfg, err := readTOML(unicornConfigPath(env.home)); err == nil {
		if ui, ok := cfg["ui"].(map[string]any); ok {
			if value, ok := ui["language"].(string); ok && value != "" {
				return parseLanguage(value)
			}
		}
	}
	return parseLanguage(systemLocale(env))
}

// systemLocale es el idioma del sistema: las variables de Unix o, en Windows, el de la
// interfaz de usuario (systemUILocale).
func systemLocale(env environment) string {
	for _, name := range []string{"LC_ALL", "LC_MESSAGES", "LANG"} {
		if value := env.getenv(name); value != "" {
			return value
		}
	}
	return systemUILocale()
}
