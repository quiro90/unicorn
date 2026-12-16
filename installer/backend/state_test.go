package main

import (
	"slices"
	"testing"
)

func TestProviderStatesGoByStageThenReportedOrder(t *testing.T) {
	names := func(list []ProviderState) (out []string) {
		for _, p := range list {
			out = append(out, p.Name)
		}
		return out
	}
	catalog := names(providerStates(nil, nil))
	if len(catalog) != len(providers) {
		t.Fatalf("sin informe van todos los del catálogo: %v", catalog)
	}

	// una de búsqueda informada primero no pasa delante de las respuestas, y las que no vienen en
	// el informe siguen en el orden del catálogo
	reported := []apiInfo{{Name: "exa"}, {Name: "openai", Model: "propio"}, {Name: "gemini"}}
	got := providerStates(reported, map[string]bool{"gemini": true})
	first := []string{"openai", "gemini"}
	want := slices.Clone(first)
	for _, name := range catalog {
		if !slices.Contains(first, name) && name != "exa" {
			want = append(want, name)
		}
	}
	searches := slices.IndexFunc(got, func(p ProviderState) bool { return p.Stage == "search" })
	want = slices.Insert(want, searches, "exa")
	if !slices.Equal(names(got), want) {
		t.Errorf("orden %v, esperado %v", names(got), want)
	}
	if got[0].Model != "propio" || got[0].Configured || !got[1].Configured {
		t.Errorf("modelo o clave mal puestos: %+v", got[:2])
	}
}
