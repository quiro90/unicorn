package main

import (
	"errors"
	"fmt"
	"io/fs"
	"os"

	"github.com/pelletier/go-toml/v2"
)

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

// writeFile escribe data en path de forma atómica.
func writeFile(path string, data []byte) error {
	return writeAtomic(path, 0o644, func(file *os.File) error {
		_, err := file.Write(data)
		return err
	})
}
