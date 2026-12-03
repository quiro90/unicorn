package main

import (
	"path/filepath"

	"github.com/pelletier/go-toml/v2"
)

// <home>/unicorn.toml es la configuración de usuario de Unicorn (unicorn-core config.rs). El
// instalador solo escribe ahí el idioma de lo que lee la persona ([ui] language, para
// `unicorn stats`; la IA siempre lee inglés); el resto es de la persona. Las claves de las API
// no pasan por este archivo: cada una está en el almacén seguro bajo su id por defecto.
func unicornConfigPath(home string) string { return filepath.Join(home, "unicorn.toml") }

// writeUnicornConfig anota el idioma en <home>/unicorn.toml, conserva lo demás y devuelve su ruta.
func writeUnicornConfig(home string, lang language) (string, error) {
	if lang == "" {
		lang = spanish
	}
	path := unicornConfigPath(home)
	cfg, err := readTOML(path)
	if err != nil {
		return "", err
	}
	ui, _ := cfg["ui"].(map[string]any)
	if ui == nil {
		ui = map[string]any{}
	}
	ui["language"] = string(lang)
	cfg["ui"] = ui
	data, err := toml.Marshal(cfg)
	if err != nil {
		return "", err
	}
	return path, writeFile(path, data)
}
