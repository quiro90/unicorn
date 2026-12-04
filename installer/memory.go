package main

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"time"

	"github.com/pelletier/go-toml/v2"
)

// La memoria de archivos es de unicorn (unicorn-core memory/): el Manager no abre su base,
// le pide todo al binario con `unicorn memory …` y recibe JSON. La exploración es lenta y se
// lanza desprendida, con prioridad baja; su avance se lee de <home>/memory/explore.json, así
// que cerrar y volver a abrir el Manager la retoma.

// Rango del tope de la memoria de archivos, igual que config.rs RELATIONS_MB.
const (
	memoryMinMB = 300
	memoryMaxMB = 1024
)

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
	return s.env.memory.start(s.env.home, "memory", "explore")
}

// MemoryCancel termina la exploración en curso. Lo guardado queda completo; la próxima retoma.
func (s *ManagerService) MemoryCancel() error {
	status, err := s.MemoryStatus()
	if err != nil || status.Running == nil {
		return err
	}
	return s.env.memory.kill(int(*status.Running))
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

// MemoryForgetProject borra todo lo aprendido de un proyecto.
func (s *ManagerService) MemoryForgetProject(project string) error {
	return s.memoryJSON(nil, "forget", "--project", project)
}

// MemoryForgetAll vacía la memoria; sigue activa y vuelve a aprender desde cero.
func (s *ManagerService) MemoryForgetAll() error {
	return s.memoryJSON(nil, "forget", "--all")
}

// MemoryExclude excluye un proyecto (borra lo aprendido y no aprende más) o lo vuelve a incluir.
func (s *ManagerService) MemoryExclude(project string, excluded bool) error {
	args := []string{"exclude", "--project", project}
	if !excluded {
		args = append(args, "--undo")
	}
	return s.memoryJSON(nil, args...)
}

// SetMemoryBudget guarda el tope de la memoria en unicorn.toml ([memory] relations_mb).
func (s *ManagerService) SetMemoryBudget(mb int) error {
	return writeMemoryBudget(s.env.home, mb)
}

// memoryJSON corre `unicorn memory args…` y decodifica su salida en out (nil: se descarta).
func (s *ManagerService) memoryJSON(out any, args ...string) error {
	data, err := s.env.memory.run(s.env.home, append([]string{"memory"}, args...)...)
	if err != nil {
		return err
	}
	if out == nil {
		return nil
	}
	return json.Unmarshal(data, out)
}

func writeMemoryBudget(home string, mb int) error {
	if mb < memoryMinMB || mb > memoryMaxMB {
		return fmt.Errorf("relations_mb must be between %d and %d", memoryMinMB, memoryMaxMB)
	}
	path := unicornConfigPath(home)
	cfg, err := readTOML(path)
	if err != nil {
		return err
	}
	memory, _ := cfg["memory"].(map[string]any)
	if memory == nil {
		memory = map[string]any{}
	}
	memory["relations_mb"] = mb
	cfg["memory"] = memory
	data, err := toml.Marshal(cfg)
	if err != nil {
		return err
	}
	return writeFile(path, data)
}

// memoryRunner es cómo el Manager habla con el binario; los tests lo reemplazan.
type memoryRunner struct {
	// run corre un comando corto y devuelve su salida.
	run func(home string, args ...string) ([]byte, error)
	// start lanza un comando desprendido, sin esperarlo.
	start func(home string, args ...string) error
	// kill termina un proceso.
	kill func(pid int) error
}

func defaultMemoryRunner() memoryRunner {
	return memoryRunner{run: runUnicorn, start: startUnicorn, kill: killProcess}
}

func runUnicorn(home string, args ...string) ([]byte, error) {
	ctx, cancel := context.WithTimeout(context.Background(), 30*time.Second)
	defer cancel()
	cmd := exec.CommandContext(ctx, filepath.Join(binDir(home), binaryName()), args...)
	hideWindow(cmd)
	out, err := cmd.Output()
	var exit *exec.ExitError
	if errors.As(err, &exit) && len(exit.Stderr) > 0 {
		return nil, errors.New(string(exit.Stderr))
	}
	return out, err
}

func startUnicorn(home string, args ...string) error {
	cmd := exec.Command(filepath.Join(binDir(home), binaryName()), args...)
	if err := startDetached(cmd); err != nil {
		return err
	}
	// sin Wait: la exploración vive sola; Release suelta el handle
	return cmd.Process.Release()
}

func killProcess(pid int) error {
	process, err := os.FindProcess(pid)
	if err != nil {
		return err
	}
	return process.Kill()
}
