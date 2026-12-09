package main

import (
	"encoding/json"
	"fmt"
	"os"
	"strings"

	"github.com/pelletier/go-toml/v2"
)

// Opciones avanzadas: lo ajustable de unicorn.toml (cuánto devuelve Unicorn y cuánto ruido
// entra). Rust es la fuente de verdad: `unicorn settings` da las claves con su rango y su valor
// por defecto, y `unicorn settings --check ARCHIVO` valida antes de guardar. El Manager solo
// edita el archivo del usuario y nunca toca claves fuera del catálogo.

// Setting es una entrada del catálogo (config.rs Setting). Default y Value son números o, en
// Kind "globs", listas de patrones.
type Setting struct {
	Key     string  `json:"key"`
	Tab     string  `json:"tab"`
	Group   string  `json:"group"`
	Unit    string  `json:"unit"`
	Kind    string  `json:"kind"`
	Min     float64 `json:"min"`
	Max     float64 `json:"max"`
	Step    float64 `json:"step"`
	Default any     `json:"default"`
	Value   any     `json:"value"`
}

// AdvancedSettings devuelve el catálogo con los valores del unicorn.toml del usuario.
func (s *ManagerService) AdvancedSettings() ([]Setting, error) {
	data, err := s.env.memory.run(s.env.home, "settings")
	if err != nil {
		return nil, err
	}
	var out []Setting
	if err := json.Unmarshal(data, &out); err != nil {
		return nil, err
	}
	return out, nil
}

// SetAdvanced guarda los valores dados ("sección.clave" → valor) en unicorn.toml.
func (s *ManagerService) SetAdvanced(values map[string]any) error {
	return s.changeAdvanced(func(cfg map[string]any, known map[string]Setting) error {
		for key, value := range values {
			setting, ok := known[key]
			if !ok {
				return fmt.Errorf("unknown setting %s", key)
			}
			v, err := tomlValue(setting, value)
			if err != nil {
				return err
			}
			sec, name := splitKey(key)
			section(cfg, sec)[name] = v
		}
		return nil
	})
}

// ResetAdvanced saca esas claves de unicorn.toml (vuelven a su valor por defecto); sin claves,
// todas las del catálogo. Una sección que queda vacía se borra.
func (s *ManagerService) ResetAdvanced(keys []string) error {
	return s.changeAdvanced(func(cfg map[string]any, known map[string]Setting) error {
		if len(keys) == 0 {
			for key := range known {
				keys = append(keys, key)
			}
		}
		for _, key := range keys {
			if _, ok := known[key]; !ok {
				return fmt.Errorf("unknown setting %s", key)
			}
			sec, name := splitKey(key)
			table, _ := cfg[sec].(map[string]any)
			if table == nil {
				continue
			}
			delete(table, name)
			if len(table) == 0 {
				delete(cfg, sec)
			}
		}
		return nil
	})
}

// changeAdvanced aplica change sobre unicorn.toml, lo escribe al lado, lo hace validar por
// unicorn y recién entonces lo pone en su lugar: un valor que Rust rechaza no llega al archivo.
func (s *ManagerService) changeAdvanced(change func(cfg map[string]any, known map[string]Setting) error) error {
	catalog, err := s.AdvancedSettings()
	if err != nil {
		return err
	}
	known := map[string]Setting{}
	for _, setting := range catalog {
		known[setting.Key] = setting
	}
	path := unicornConfigPath(s.env.home)
	cfg, err := readTOML(path)
	if err != nil {
		return err
	}
	if err := change(cfg, known); err != nil {
		return err
	}
	data, err := toml.Marshal(cfg)
	if err != nil {
		return err
	}
	candidate := path + ".check"
	if err := writeFile(candidate, data); err != nil {
		return err
	}
	defer os.Remove(candidate)
	if _, err := s.env.memory.run(s.env.home, "settings", "--check", candidate); err != nil {
		return fmt.Errorf("%s", strings.TrimSpace(strings.TrimPrefix(strings.TrimSpace(err.Error()), "error:")))
	}
	return os.Rename(candidate, path)
}

// tomlValue convierte lo que llega de la ventana (JSON: números float64, listas []any) al tipo
// que espera Rust: un entero escrito como 5.0 no se lee como entero.
func tomlValue(setting Setting, value any) (any, error) {
	switch setting.Kind {
	case "int":
		n, ok := value.(float64)
		if !ok || n != float64(int64(n)) {
			return nil, fmt.Errorf("%s must be a whole number", setting.Key)
		}
		return int64(n), nil
	case "float":
		n, ok := value.(float64)
		if !ok {
			return nil, fmt.Errorf("%s must be a number", setting.Key)
		}
		return n, nil
	case "globs":
		items, ok := value.([]any)
		if !ok {
			return nil, fmt.Errorf("%s must be a list", setting.Key)
		}
		globs := make([]string, 0, len(items))
		for _, item := range items {
			glob, ok := item.(string)
			if !ok {
				return nil, fmt.Errorf("%s must be a list of patterns", setting.Key)
			}
			globs = append(globs, glob)
		}
		return globs, nil
	}
	return nil, fmt.Errorf("%s: unknown kind %s", setting.Key, setting.Kind)
}

// splitKey separa "output.max_candidates" en sección y clave.
func splitKey(key string) (string, string) {
	sec, name, _ := strings.Cut(key, ".")
	return sec, name
}
