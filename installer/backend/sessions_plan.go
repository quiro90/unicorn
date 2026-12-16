package main

import (
	"os"
	"path/filepath"
	"slices"
)

// Lo que propone la ventana antes de activar: no descarga ni escribe nada.

// SessionsPlan es lo que propone activar: un `llama-server` ya instalado o una build a
// descargar, y el modelo.
type SessionsPlan struct {
	Found []LlamaServer `json:"found"`
	// Build es la build del catálogo para este equipo (nil si no hay para este sistema).
	Build *PlanBuild `json:"build"`
	// Models son los del catálogo, del más liviano al más pesado, y Recommended, cuál conviene acá.
	Models      []PlanModel    `json:"models"`
	Recommended Recommendation `json:"recommended"`
}

type PlanBuild struct {
	Tag   string `json:"tag"`
	Name  string `json:"name"`
	Accel string `json:"accel"`
	Size  int64  `json:"size"`
}

type PlanModel struct {
	// Name lo identifica en el catálogo; Title es su nombre visible.
	Name  string `json:"name"`
	Title string `json:"title"`
	File  string `json:"file"`
	Path  string `json:"path"`
	Size  int64  `json:"size"`
	// MemoryGB es lo que ocupa en uso, aproximado.
	MemoryGB int  `json:"memory_gb"`
	Present  bool `json:"present"`
	// InUse: es el de [sessions] model.
	InUse bool `json:"in_use"`
}

// SessionsPlan dice qué hay instalado y qué se descargaría, con su tamaño.
func (s *ManagerService) SessionsPlan() (SessionsPlan, error) {
	catalog := s.env.llama.catalog
	plan := SessionsPlan{Found: findServers(s.env.home, s.env.llama, s.env.getenv, catalog.Build)}
	if b, ok := catalog.pick(s.env.llama); ok {
		plan.Build = &PlanBuild{Tag: catalog.Tag, Name: b.Name, Accel: b.Accel, Size: b.Size}
		// primero la build propia con la aceleración propuesta: la ventana elige la primera al día
		rank := func(s LlamaServer) int {
			if s.Own && filepath.Base(filepath.Dir(s.Path)) == b.Accel {
				return 0
			}
			return 1
		}
		slices.SortStableFunc(plan.Found, func(a, c LlamaServer) int { return rank(a) - rank(c) })
	}
	current, _ := catalog.modelAt(s.env.home, readSessionsConfig(s.env.home).model)
	for _, m := range catalog.Models {
		file := m.Files[0]
		info, err := os.Stat(m.path(s.env.home))
		plan.Models = append(plan.Models, PlanModel{Name: m.Name, Title: m.Title, File: file.Name, Path: m.path(s.env.home),
			Size: file.Size, MemoryGB: m.MemoryGB, Present: err == nil && info.Size() == file.Size, InUse: m.Name == current.Name})
	}
	if len(catalog.Models) > 0 {
		light, big := catalog.Models[0].Name, catalog.Models[len(catalog.Models)-1].Name
		accel := ""
		if plan.Build != nil {
			accel = plan.Build.Accel
		}
		plan.Recommended = recommend(light, big, accel, s.env.llama.hardware())
	}
	return plan, nil
}
