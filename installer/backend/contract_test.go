package main

import (
	"encoding/json"
	"os"
	"path/filepath"
	"testing"
)

// Lo que el Manager repite de Rust porque lo necesita sin la CLI. El mismo archivo lo comprueban
// los tests de unicorn-core (calibrate.rs y cloud/catalog.rs): cambiar un solo lado hace fallar.
func TestSessionsContractWithRust(t *testing.T) {
	data, err := os.ReadFile(filepath.Join("..", "..", "tests", "contracts", "sessions.json"))
	if err != nil {
		t.Fatal(err)
	}
	var contract struct {
		BlockTokens           struct{ Read, Write int } `json:"block_tokens"`
		CloudflareAlternative string                    `json:"cloudflare_alternative"`
		CloudProviders        []struct {
			Name  string `json:"name"`
			KeyID string `json:"key_id"`
		} `json:"cloud_providers"`
	}
	if err := json.Unmarshal(data, &contract); err != nil {
		t.Fatal(err)
	}
	if contract.BlockTokens.Read != blockReadTokens || contract.BlockTokens.Write != blockWriteTokens {
		t.Errorf("tokens por bloque: %+v", contract.BlockTokens)
	}
	if contract.CloudflareAlternative != cloudflareAlternative {
		t.Errorf("alternativa de Cloudflare: %q", contract.CloudflareAlternative)
	}
	if len(contract.CloudProviders) != len(cloudProviders) {
		t.Fatalf("proveedores: %+v", contract.CloudProviders)
	}
	for i, p := range cloudProviders {
		if want := contract.CloudProviders[i]; p.name != want.Name || p.keyID != want.KeyID {
			t.Errorf("ficha %d: %s %s, esperado %+v", i, p.name, p.keyID, want)
		}
	}
}
