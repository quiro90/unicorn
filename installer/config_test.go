package main

import (
	"os"
	"testing"
)

func TestWriteConfigPerEngine(t *testing.T) {
	cases := []struct {
		name string
		plan Plan
		want map[string]any
	}{
		{"none", Plan{Engine: engineNone}, map[string]any{"semantic": "none"}},
		{"potion", Plan{Engine: enginePotion}, map[string]any{
			"semantic": "potion", "embed_model": "models/potion-code-16m-v2",
		}},
		{"qwen", Plan{Engine: engineQwen}, map[string]any{
			"semantic": "qwen", "embed_model": qwenEmbedModelPath, "rerank": false,
		}},
		{"qwen con reranker", Plan{Engine: engineQwen, Rerank: true}, map[string]any{
			"semantic": "qwen", "embed_model": qwenEmbedModelPath, "rerank_model": qwenRerankPath, "rerank": false,
		}},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			home := t.TempDir()
			if err := writeConfig(home, tc.plan); err != nil {
				t.Fatal(err)
			}
			got, err := readConfig(home)
			if err != nil {
				t.Fatal(err)
			}
			if len(got) != len(tc.want) {
				t.Fatalf("claves inesperadas: %v", got)
			}
			for key, value := range tc.want {
				if got[key] != value {
					t.Errorf("%s = %v, se esperaba %v", key, got[key], value)
				}
			}
		})
	}
}

func TestWriteConfigKeepsForeignKeysAndDropsStaleOnes(t *testing.T) {
	home := t.TempDir()
	existing := "semantic = \"qwen\"\nembed_model = \"models/viejo\"\nsemantic_candidates = 80\n"
	if err := os.WriteFile(configPath(home), []byte(existing), 0o644); err != nil {
		t.Fatal(err)
	}
	if err := writeConfig(home, Plan{Engine: engineNone}); err != nil {
		t.Fatal(err)
	}
	got, err := readConfig(home)
	if err != nil {
		t.Fatal(err)
	}
	if got["semantic"] != "none" || got["semantic_candidates"] != int64(80) {
		t.Fatalf("configuración inesperada: %v", got)
	}
	if _, stale := got["embed_model"]; stale {
		t.Fatalf("embed_model debería haberse quitado: %v", got)
	}
}

func TestWriteConfigRejectsInvalidExistingFile(t *testing.T) {
	home := t.TempDir()
	if err := os.WriteFile(configPath(home), []byte("esto no es toml ="), 0o644); err != nil {
		t.Fatal(err)
	}
	if err := writeConfig(home, Plan{Engine: engineNone}); err == nil {
		t.Fatal("se esperaba un error por el config.toml inválido")
	}
}
