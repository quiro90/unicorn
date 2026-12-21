package main

import (
	"errors"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"strings"

	"github.com/pelletier/go-toml/v2"
)

// <home>/unicorn.toml es la configuración de usuario de Unicorn (unicorn-core config.rs). El
// manager escribe ahí el idioma de lo que lee la persona ([ui] language, para `unicorn stats`;
// la IA siempre lee inglés) y las opciones avanzadas del catálogo de `unicorn settings`
// (advanced.go); el resto es de la persona.
func unicornConfigPath(home string) string { return filepath.Join(home, "unicorn.toml") }

// resetIncompatible vacía unicorn.toml si el CLI recién instalado ya no lo acepta
// (`settings --check --compatible`) y devuelve el nombre si lo restableció. El CLI distingue un
// formato inválido de un fallo al leer o al ejecutar el validador; esto último es un error. Un
// archivo vacío vuelve a los predeterminados del catálogo vigente.
func resetIncompatible(env environment, ui UI) ([]string, error) {
	path := unicornConfigPath(env.home)
	if _, err := os.Stat(path); errors.Is(err, fs.ErrNotExist) {
		return nil, nil
	} else if err != nil {
		return nil, err
	}
	out, err := env.cli.run(env.home, "settings", "--check", path, "--compatible")
	if err != nil {
		return nil, err
	}
	switch strings.TrimSpace(string(out)) {
	case "true":
		return nil, nil
	case "false":
		if err := writeFile(path, nil, 0o644); err != nil {
			return nil, err
		}
		name := filepath.Base(path)
		ui.Warn(fmt.Sprintf(ui.Lang().text("Se restableció %s a sus valores predeterminados.", "Reset %s to its defaults."), name))
		return []string{name}, nil
	default:
		return nil, fmt.Errorf(ui.Lang().text("respuesta inválida al verificar %s", "invalid response while checking %s"), path)
	}
}

// writeUnicornConfig anota el idioma en <home>/unicorn.toml, conserva lo demás y devuelve su ruta.
func writeUnicornConfig(home string, lang language) (string, error) {
	err := updateUnicornConfig(home, func(cfg map[string]any) {
		section(cfg, "ui")["language"] = string(lang)
	})
	return unicornConfigPath(home), err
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
	return writeFile(path, data, 0o644)
}

// writeChecked escribe cfg al lado de unicorn.toml, lo hace validar con `unicorn settings --check`
// y recién entonces lo pone en su lugar: un valor que Rust rechaza no llega al archivo. El error
// que vuelve es el mensaje de Rust, sin su prefijo `error:`.
func writeChecked(env environment, cfg map[string]any) error {
	path := unicornConfigPath(env.home)
	data, err := toml.Marshal(cfg)
	if err != nil {
		return err
	}
	candidate := path + ".check"
	if err := writeFile(candidate, data, 0o644); err != nil {
		return err
	}
	defer os.Remove(candidate)
	if _, err := env.cli.run(env.home, "settings", "--check", candidate); err != nil {
		return errors.New(strings.TrimSpace(strings.TrimPrefix(strings.TrimSpace(err.Error()), "error:")))
	}
	return os.Rename(candidate, path)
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
