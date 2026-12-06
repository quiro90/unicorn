package main

import (
	"errors"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"

	"github.com/pelletier/go-toml/v2"
)

// <home>/unicorn.toml es la configuración de usuario de Unicorn (unicorn-core config.rs). El
// manager escribe ahí el idioma de lo que lee la persona ([ui] language, para `unicorn stats`;
// la IA siempre lee inglés), el tope de la memoria ([memory] relations_mb), la memoria de
// sesiones ([sessions]) y las opciones avanzadas del catálogo de `unicorn settings`
// (advanced.go); el resto es de la persona. Las claves de las API no pasan por este archivo: cada una está en
// el almacén seguro bajo su id por defecto.
func unicornConfigPath(home string) string { return filepath.Join(home, "unicorn.toml") }

// writeUnicornConfig anota el idioma en <home>/unicorn.toml, conserva lo demás y devuelve su ruta.
func writeUnicornConfig(home string, lang language) (string, error) {
	err := updateUnicornConfig(home, func(cfg map[string]any) {
		section(cfg, "ui")["language"] = string(lang)
	})
	return unicornConfigPath(home), err
}

// writeMemoryBudget anota el tope de la memoria de archivos ([memory] relations_mb).
func writeMemoryBudget(home string, mb int, lang language) error {
	if mb < memoryMinMB || mb > memoryMaxMB {
		return fmt.Errorf(lang.text("relations_mb debe estar entre %d y %d", "relations_mb must be between %d and %d"), memoryMinMB, memoryMaxMB)
	}
	return updateUnicornConfig(home, func(cfg map[string]any) {
		section(cfg, "memory")["relations_mb"] = mb
	})
}

// updateUnicornConfig lee unicorn.toml, aplica change y lo vuelve a escribir conservando el resto.
func updateUnicornConfig(home string, change func(cfg map[string]any)) error {
	path := unicornConfigPath(home)
	cfg, err := readTOML(path)
	if err != nil {
		return err
	}
	change(cfg)
	data, err := toml.Marshal(cfg)
	if err != nil {
		return err
	}
	return writeFile(path, data)
}

// section es la tabla name de cfg; la crea si falta.
func section(cfg map[string]any, name string) map[string]any {
	table, _ := cfg[name].(map[string]any)
	if table == nil {
		table = map[string]any{}
		cfg[name] = table
	}
	return table
}

// readTOML lee un archivo TOML como mapa; si no existe devuelve un mapa vacío.
func readTOML(path string) (map[string]any, error) {
	data, err := os.ReadFile(path)
	if errors.Is(err, fs.ErrNotExist) {
		return map[string]any{}, nil
	}
	if err != nil {
		return nil, err
	}
	table := map[string]any{}
	if err := toml.Unmarshal(data, &table); err != nil {
		return nil, fmt.Errorf("configuración inválida en %s: %w", path, err)
	}
	return table, nil
}
