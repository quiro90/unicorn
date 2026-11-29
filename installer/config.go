package main

import (
	"errors"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"

	"github.com/pelletier/go-toml/v2"
)

// Claves de config.toml que maneja el instalador (neural.rs::Config). Las
// rutas de modelos son relativas a <home>.
const (
	keySemantic    = "semantic"
	keyEmbedModel  = "embed_model"
	keyRerankModel = "rerank_model"
	keyRerank      = "rerank"

	potionModelPath    = "models/potion-code-16m-v2"
	qwenEmbedModelPath = "models/qwen3-embedding-0.6b-q8_0/model.gguf"
	qwenRerankPath     = "models/qwen3-reranker-0.6b-q8_0/model.gguf"
)

func configPath(home string) string { return filepath.Join(home, "config.toml") }

// readConfig lee <home>/config.toml; si no existe devuelve un mapa vacío.
func readConfig(home string) (map[string]any, error) { return readTOML(configPath(home)) }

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

// writeTOML escribe table en path de forma atómica.
func writeTOML(path string, table map[string]any) error {
	data, err := toml.Marshal(table)
	if err != nil {
		return err
	}
	return writeFile(path, data)
}

// writeFile escribe data en path de forma atómica.
func writeFile(path string, data []byte) error {
	return writeAtomic(path, 0o644, func(file *os.File) error {
		_, err := file.Write(data)
		return err
	})
}

// applyPlan pone en config las claves del motor elegido y conserva las demás.
func applyPlan(config map[string]any, plan Plan) {
	delete(config, keyEmbedModel)
	delete(config, keyRerankModel)
	delete(config, keyRerank)
	config[keySemantic] = string(plan.Engine)
	switch plan.Engine {
	case enginePotion:
		config[keyEmbedModel] = potionModelPath
	case engineQwen:
		config[keyEmbedModel] = qwenEmbedModelPath
		if plan.Rerank {
			config[keyRerankModel] = qwenRerankPath
		}
		config[keyRerank] = false
	}
}

// writeConfig escribe <home>/config.toml según el plan, conservando las claves
// que el instalador no maneja.
func writeConfig(home string, plan Plan) error {
	config, err := readConfig(home)
	if err != nil {
		return err
	}
	applyPlan(config, plan)
	return writeTOML(configPath(home), config)
}

// installedEngine es el motor de una instalación anterior, o "" si no hay.
func installedEngine(home string) Engine {
	config, err := readConfig(home)
	if err != nil {
		return ""
	}
	semantic, _ := config[keySemantic].(string)
	return Engine(semantic)
}
