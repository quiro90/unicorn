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
// la IA siempre lee inglés), el tope de la memoria ([memory] relations_mb), la memoria de
// sesiones ([sessions] y [sessions_cloud]) y las opciones avanzadas del catálogo de `unicorn settings`
// (advanced.go); el resto es de la persona. Las claves de las API no pasan por este archivo: cada una está en
// el almacén seguro bajo su id por defecto.
func unicornConfigPath(home string) string { return filepath.Join(home, "unicorn.toml") }

// resetIncompatible vacía unicorn.toml o apis.toml si el CLI recién instalado ya no los acepta
// (`--check --compatible`) y devuelve los nombres de los que restableció. El CLI distingue un
// formato inválido de un fallo al leer o al ejecutar el validador; esto último es un error.
// Un archivo vacío vuelve a los predeterminados del catálogo vigente.
func resetIncompatible(env environment, ui UI) ([]string, error) {
	var reset []string
	for _, file := range []struct{ command, path string }{
		{"settings", unicornConfigPath(env.home)}, {"apis", apisPath(env.home)},
	} {
		if _, err := os.Stat(file.path); errors.Is(err, fs.ErrNotExist) {
			continue
		} else if err != nil {
			return reset, err
		}
		out, err := env.cli.run(env.home, file.command, "--check", file.path, "--compatible")
		if err != nil {
			return reset, err
		}
		switch strings.TrimSpace(string(out)) {
		case "true":
			continue
		case "false":
			if err := writeFile(file.path, nil, 0o644); err != nil {
				return reset, err
			}
			name := filepath.Base(file.path)
			reset = append(reset, name)
			ui.Warn(fmt.Sprintf(ui.Lang().text("Se restableció %s a sus valores predeterminados.", "Reset %s to its defaults."), name))
		default:
			return reset, fmt.Errorf(ui.Lang().text("respuesta inválida al verificar %s", "invalid response while checking %s"), file.path)
		}
	}
	return reset, nil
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

// updateChecked cambia la sección name de unicorn.toml y la guarda solo si Rust la valida.
func updateChecked(env environment, name string, change func(t map[string]any)) error {
	path := unicornConfigPath(env.home)
	cfg, err := readTOML(path)
	if err != nil {
		return err
	}
	change(section(cfg, name))
	return writeChecked(env, path, "settings", cfg)
}

// writeChecked escribe cfg al lado de path, lo hace validar con `unicorn <command> --check` y
// recién entonces lo pone en su lugar: un valor que Rust rechaza no llega al archivo. El error
// que vuelve es el mensaje de Rust, sin su prefijo `error:`.
func writeChecked(env environment, path, command string, cfg map[string]any) error {
	data, err := toml.Marshal(cfg)
	if err != nil {
		return err
	}
	candidate := path + ".check"
	if err := writeFile(candidate, data, 0o644); err != nil {
		return err
	}
	defer os.Remove(candidate)
	if _, err := env.cli.run(env.home, command, "--check", candidate); err != nil {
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
