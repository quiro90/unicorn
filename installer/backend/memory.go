package main

import (
	"errors"
	"fmt"
)

// La memoria de archivos es de unicorn (unicorn-core memory/): el Manager no abre su base,
// le pide todo al binario con `unicorn memory …` y recibe JSON. La exploración es lenta y se
// lanza desprendida, con prioridad baja; su avance se lee de <home>/memory/explore.json, así
// que cerrar y volver a abrir el Manager la retoma.

// MemoryProject es un proyecto de la memoria (store.rs ProjectInfo).
type MemoryProject struct {
	Root       string `json:"root"`
	Files      int64  `json:"files"`
	Pairs      int64  `json:"pairs"`
	Excluded   bool   `json:"excluded"`
	ExploredAt int64  `json:"explored_at"`
}

// MemoryProgress es el avance de la última exploración (explore.rs Progress).
type MemoryProgress struct {
	Pid      uint32   `json:"pid"`
	Phase    string   `json:"phase"`
	Current  string   `json:"current"`
	Done     int      `json:"done"`
	Total    int      `json:"total"`
	Started  int64    `json:"started"`
	Finished int64    `json:"finished"`
	Notes    []string `json:"notes"`
	Error    *string  `json:"error"`
}

// MemoryStatus es lo que muestra el resumen de la memoria.
type MemoryStatus struct {
	Projects  []MemoryProject `json:"projects"`
	SizeBytes uint64          `json:"size_bytes"`
	BudgetMB  uint64          `json:"budget_mb"`
	// Running es el PID de la exploración en curso; nil si no hay.
	Running  *uint32         `json:"running"`
	Progress *MemoryProgress `json:"progress"`
}

// MemoryRelated es un archivo relacionado (store.rs Related).
type MemoryRelated struct {
	Path    string  `json:"path"`
	Score   float64 `json:"score"`
	Seen    int64   `json:"seen"`
	Git     float64 `json:"git"`
	Used    float64 `json:"used"`
	LastUse int64   `json:"last_use"`
}

// MemoryFile es un archivo con sus relaciones (store.rs FileEntry).
type MemoryFile struct {
	Path      string          `json:"path"`
	Relations []MemoryRelated `json:"relations"`
}

// MemoryListing es una página de la vista Controlar (store.rs Listing).
type MemoryListing struct {
	Total int64        `json:"total"`
	Files []MemoryFile `json:"files"`
}

// MemoryStatus pide el estado al binario.
func (s *ManagerService) MemoryStatus() (MemoryStatus, error) {
	var status MemoryStatus
	err := s.memoryJSON(&status, "status")
	return status, err
}

// MemoryExplore lanza la exploración desprendida y vuelve enseguida.
func (s *ManagerService) MemoryExplore() error {
	return s.env.cli.start(s.env.home, "memory", "explore")
}

// MemoryCancel termina la exploración en curso. Lo guardado queda completo; la próxima retoma.
func (s *ManagerService) MemoryCancel() error {
	status, err := s.MemoryStatus()
	if err != nil || status.Running == nil {
		return err
	}
	return s.env.cli.kill(int(*status.Running))
}

// MemoryList devuelve una página de archivos de un proyecto, filtrados por texto de la ruta.
func (s *ManagerService) MemoryList(project, filter string, offset, limit int) (MemoryListing, error) {
	var listing MemoryListing
	err := s.memoryJSON(&listing, "list", "--project", project, "--filter", filter,
		"--offset", fmt.Sprint(offset), "--limit", fmt.Sprint(limit))
	return listing, err
}

// MemoryForgetFile borra un archivo con todas sus relaciones.
func (s *ManagerService) MemoryForgetFile(project, path string) error {
	return s.memoryJSON(nil, "forget", "--project", project, "--file", path)
}

// MemoryForgetPair borra solo la relación entre dos archivos.
func (s *ManagerService) MemoryForgetPair(project, a, b string) error {
	return s.memoryJSON(nil, "forget", "--project", project, "--pair", a, b)
}

// MemoryForgetProjects borra todo lo aprendido de esos proyectos.
func (s *ManagerService) MemoryForgetProjects(projects []string) error {
	return s.memoryProjects("forget", projects)
}

// MemoryForgetAll vacía la memoria; sigue activa y vuelve a aprender desde cero.
func (s *ManagerService) MemoryForgetAll() error {
	return s.memoryJSON(nil, "forget", "--all")
}

// MemoryExclude excluye esos proyectos (borra lo aprendido y no aprende más) o los vuelve a incluir.
func (s *ManagerService) MemoryExclude(projects []string, excluded bool) error {
	return s.memoryProjects("exclude", projects, undoUnless(excluded)...)
}

func undoUnless(excluded bool) []string {
	if excluded {
		return nil
	}
	return []string{"--undo"}
}

// memoryProjects corre command sobre todos los proyectos en una sola llamada: el núcleo los cambia
// en una transacción, todos o ninguno. Por eso una selección que no entra se rechaza, no se parte.
func (s *ManagerService) memoryProjects(command string, projects []string, options ...string) error {
	args := append([]string{command}, options...)
	size := 0
	for _, project := range projects {
		args = append(args, "--project", project)
		size += len(`--project "" `) + len(project)
	}
	if size > maxListArgs {
		return errors.New(initialLanguage(s.env).text(
			"son demasiados proyectos para una sola vez: marcá menos", "too many projects at once: select fewer"))
	}
	return s.memoryJSON(nil, args...)
}

// memoryJSON corre `unicorn memory args…` y decodifica su salida en out (nil: se descarta).
func (s *ManagerService) memoryJSON(out any, args ...string) error {
	return cliJSON(s.env, out, append([]string{"memory"}, args...)...)
}
