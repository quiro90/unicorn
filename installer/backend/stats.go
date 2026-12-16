package main

import (
	"encoding/json"
	"errors"
	"io/fs"
	"os"
	"path/filepath"
	"sort"
)

// Las estadísticas las escribe unicorn en <home>/stats.json (unicorn-core stats/); el manager
// solo las lee. El formato es el de stats `Stats` versión 2: si cambia la versión, se muestra el
// aviso en vez de adivinar.
const statsVersion = 2

// latencyBucketsMS son los límites superiores (ms) de los rangos de ms_hist, copiados de
// stats/project.rs BUCKETS_MS; el último rango (16.º) es "más de 30 s".
var latencyBucketsMS = []uint64{1, 2, 5, 10, 20, 50, 100, 200, 500, 1_000, 2_000, 5_000, 10_000, 20_000, 30_000}

// statsKinds son los tipos de llamada en el orden de stats/usage.rs `Kind`. "hook" es la salida
// de un comando que la IA corrió por su cuenta: no es una consulta.
var statsKinds = []string{"search", "list", "read", "document", "web", "other", "hook"}

const hookKind = "hook"

// statsFile es el JSON tal como lo escribe unicorn.
type statsFile struct {
	V        int                     `json:"v"`
	Projects map[string]statsProject `json:"projects"`
}

type statsProject struct {
	Since     uint64                `json:"since"`
	Last      uint64                `json:"last"`
	Queries   uint64                `json:"queries"`
	MSTotal   uint64                `json:"ms_total"`
	MSHist    [16]uint64            `json:"ms_hist"`
	Files     uint64                `json:"files"`
	Searches  uint64                `json:"searches"`
	CacheHit  uint64                `json:"cache_hit"`
	CacheMiss uint64                `json:"cache_miss"`
	IndexRuns uint64                `json:"index_runs"`
	IndexMS   uint64                `json:"index_ms"`
	Kinds     map[string]statsUsage `json:"kinds"`
}

// statsUsage son las llamadas, el crudo (lo que habría dado la herramienta sola) y lo entregado
// (tokens) de un tipo. Es la única cuenta de ahorro del manager.
type statsUsage struct {
	Calls uint64 `json:"calls"`
	Raw   uint64 `json:"raw"`
	Out   uint64 `json:"out"`
}

func (u *statsUsage) add(other statsUsage) {
	u.Calls += other.Calls
	u.Raw += other.Raw
	u.Out += other.Out
}

// saved son los tokens que la IA no tuvo que recibir; 0 si se entregó más que el crudo.
func (u statsUsage) saved() uint64 {
	if u.Out >= u.Raw {
		return 0
	}
	return u.Raw - u.Out
}

// savedPct es lo ahorrado como porcentaje redondeado del crudo.
func (u statsUsage) savedPct() uint64 {
	if u.Raw == 0 {
		return 0
	}
	return (u.saved()*100 + u.Raw/2) / u.Raw
}

// Stats es lo que ve la ventana. Available en falso trae Reason ("missing" o "format").
type Stats struct {
	Available bool           `json:"available"`
	Reason    string         `json:"reason"`
	Total     ProjectStats   `json:"total"`
	Projects  []ProjectStats `json:"projects"`
	// BucketsMS son los límites de Latency (uno menos: el último rango no tiene tope).
	BucketsMS []uint64 `json:"bucketsMs"`
}

type ProjectStats struct {
	Path        string     `json:"path"`
	Since       uint64     `json:"since"`
	Last        uint64     `json:"last"`
	Queries     uint64     `json:"queries"`
	AvgMS       uint64     `json:"avgMs"`
	Latency     [16]uint64 `json:"latency"`
	Files       uint64     `json:"files"`
	Searches    uint64     `json:"searches"`
	CacheHitPct uint64     `json:"cacheHitPct"`
	IndexRuns   uint64     `json:"indexRuns"`
	IndexMS     uint64     `json:"indexMs"`
	// TokensOut es lo entregado al responder consultas (sin el hook).
	TokensOut uint64 `json:"tokensOut"`
	// TokensRaw, TokensSaved y SavedPct suman todos los tipos, el hook incluido.
	TokensRaw   uint64 `json:"tokensRaw"`
	TokensSaved uint64 `json:"tokensSaved"`
	SavedPct    uint64 `json:"savedPct"`
	// Kinds son los tipos con llamadas, en el orden de statsKinds.
	Kinds []KindStats `json:"kinds"`

	msTotal, cacheHit, cacheMiss uint64
	usage                        map[string]statsUsage
}

// KindStats es el ahorro de un tipo de llamada.
type KindStats struct {
	Kind     string `json:"kind"`
	Calls    uint64 `json:"calls"`
	Raw      uint64 `json:"raw"`
	Out      uint64 `json:"out"`
	Saved    uint64 `json:"saved"`
	SavedPct uint64 `json:"savedPct"`
}

func statsPath(home string) string { return filepath.Join(home, "stats.json") }

// readStats lee <home>/stats.json sin escribirlo nunca.
func readStats(home string) Stats {
	out := Stats{BucketsMS: latencyBucketsMS, Projects: []ProjectStats{}}
	data, err := os.ReadFile(statsPath(home))
	if errors.Is(err, fs.ErrNotExist) {
		out.Reason = "missing"
		return out
	}
	var file statsFile
	if err != nil || json.Unmarshal(data, &file) != nil || file.V != statsVersion {
		out.Reason = "format"
		return out
	}
	out.Available = true
	total := ProjectStats{}
	for path, p := range file.Projects {
		project := projectStats(path, p)
		out.Projects = append(out.Projects, project)
		total.add(project)
	}
	sort.Slice(out.Projects, func(i, j int) bool {
		a, b := out.Projects[i], out.Projects[j]
		return a.Queries > b.Queries || (a.Queries == b.Queries && a.Path < b.Path)
	})
	out.Total = total.finish()
	return out
}

func projectStats(path string, p statsProject) ProjectStats {
	return ProjectStats{
		Path: path, Since: p.Since, Last: p.Last, Queries: p.Queries, Latency: p.MSHist, Files: p.Files,
		Searches: p.Searches, IndexRuns: p.IndexRuns, IndexMS: p.IndexMS,
		msTotal: p.MSTotal, cacheHit: p.CacheHit, cacheMiss: p.CacheMiss, usage: p.Kinds,
	}.finish()
}

// add suma other (para el total); since es el menor distinto de cero.
func (s *ProjectStats) add(other ProjectStats) {
	if s.Since == 0 || (other.Since != 0 && other.Since < s.Since) {
		s.Since = other.Since
	}
	s.Last = max(s.Last, other.Last)
	s.Queries += other.Queries
	for i := range s.Latency {
		s.Latency[i] += other.Latency[i]
	}
	s.Files += other.Files
	s.Searches += other.Searches
	s.IndexRuns += other.IndexRuns
	s.IndexMS += other.IndexMS
	s.msTotal += other.msTotal
	s.cacheHit += other.cacheHit
	s.cacheMiss += other.cacheMiss
	if s.usage == nil {
		s.usage = map[string]statsUsage{}
	}
	for kind, u := range other.usage {
		sum := s.usage[kind]
		sum.add(u)
		s.usage[kind] = sum
	}
}

// finish calcula los promedios y el ahorro a partir de los totales.
func (s ProjectStats) finish() ProjectStats {
	if s.Queries > 0 {
		s.AvgMS = s.msTotal / s.Queries
	}
	if lookups := s.cacheHit + s.cacheMiss; lookups > 0 {
		s.CacheHitPct = s.cacheHit * 100 / lookups
	}
	var all statsUsage
	s.Kinds = []KindStats{}
	for _, kind := range statsKinds {
		u, ok := s.usage[kind]
		if !ok || u.Calls == 0 {
			continue
		}
		all.add(u)
		if kind != hookKind {
			s.TokensOut += u.Out
		}
		s.Kinds = append(s.Kinds, KindStats{
			Kind: kind, Calls: u.Calls, Raw: u.Raw, Out: u.Out, Saved: u.saved(), SavedPct: u.savedPct(),
		})
	}
	s.TokensRaw, s.TokensSaved, s.SavedPct = all.Raw, all.saved(), all.savedPct()
	return s
}
