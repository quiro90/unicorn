package main

import (
	"bytes"
	"path/filepath"

	"github.com/pelletier/go-toml/v2"
)

// <home>/unicorn.toml es la configuración de usuario de Unicorn (unicorn-core config.rs). El
// instalador solo escribe ahí el id de la key de Brave ([web.keys]); el resto es de la persona.
const (
	// braveSource es la fuente que necesita key; su id en el almacén es braveKeyID.
	braveSource = "brave"
	braveKeyID  = "UNICORN_KEY_BRAVE"

	keysComment = "# Id de cada key en el almacén seguro del sistema (o variable de entorno).\n"
)

func unicornConfigPath(home string) string { return filepath.Join(home, "unicorn.toml") }

// freeWebSources son las fuentes web que funcionan sin configurar (los nombres
// de unicorn-core sources/web); siempre están activas.
var freeWebSources = []string{"wikipedia", "stackoverflow", "github", "hackernews", "arxiv", "crates", "npm", "pypi", "ddg"}

// applyUnicornConfig pone en cfg el id de la key de Brave y conserva todo lo demás.
func applyUnicornConfig(cfg map[string]any, plan Plan) {
	web, _ := cfg["web"].(map[string]any)
	if web == nil {
		web = map[string]any{}
	}
	keys, _ := web["keys"].(map[string]any)
	if keys == nil {
		keys = map[string]any{}
	}
	keys[braveSource] = braveKeyID
	web["keys"] = keys
	cfg["web"] = web
}

// writeUnicornConfig anota la key de Brave en <home>/unicorn.toml y devuelve su ruta; sin
// Brave no hay nada que escribir y devuelve "".
func writeUnicornConfig(home string, plan Plan) (string, error) {
	if !plan.Brave {
		return "", nil
	}
	path := unicornConfigPath(home)
	cfg, err := readTOML(path)
	if err != nil {
		return "", err
	}
	applyUnicornConfig(cfg, plan)
	data, err := toml.Marshal(cfg)
	if err != nil {
		return "", err
	}
	data = bytes.Replace(data, []byte("[web.keys]"), []byte(keysComment+"[web.keys]"), 1)
	return path, writeFile(path, data)
}
