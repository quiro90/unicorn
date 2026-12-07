package main

import (
	"encoding/json"
	"errors"
	"io/fs"
	"os"
	"path/filepath"
	"sort"
)

// Las estadísticas las escribe unicorn en <home>/stats.json (unicorn-core stats.rs); el
// manager solo las lee. El formato es el de stats.rs `Stats` versión 1: si cambia la versión,
// se muestra el aviso en vez de adivinar.
const statsVersion = 1

// latencyBucketsMS son los límites superiores (ms) de los rangos de ms_hist, copiados de
// stats.rs BUCKETS_MS; el último rango (16.º) es "más de 30 s".
var latencyBucketsMS = []uint64{1, 2, 5, 10, 20, 50, 100, 200, 500, 1_000, 2_000, 5_000, 10_000, 20_000, 30_000}

// statsFile es el JSON tal como lo escribe stats.rs.
type statsFile struct {
	V        int                     `json:"v"`
	Projects map[string]statsProject `json:"projects"`
}

type statsProject struct {
	Since         uint64     `json:"since"`
	Last          uint64     `json:"last"`
	Queries       uint64     `json:"queries"`
	MSTotal       uint64     `json:"ms_total"`
	MSHist        [16]uint64 `json:"ms_hist"`
	Files         uint64     `json:"files"`
	TokensOut     uint64     `json:"tokens_out"`
	TokensAvoided uint64     `json:"tokens_avoided"`
	Searches      uint64     `json:"searches"`
	CacheHit      uint64     `json:"cache_hit"`
	CacheMiss     uint64     `json:"cache_miss"`
	IndexRuns     uint64     `json:"index_runs"`
	IndexMS       uint64     `json:"index_ms"`
	ReducedRuns   uint64     `json:"reduced_runs"`
	ReducedTokens uint64     `json:"reduced_tokens"`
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
	Path          string     `json:"path"`
	Since         uint64     `json:"since"`
	Last          uint64     `json:"last"`
	Queries       uint64     `json:"queries"`
	AvgMS         uint64     `json:"avgMs"`
	Latency       [16]uint64 `json:"latency"`
	Files         uint64     `json:"files"`
	TokensOut     uint64     `json:"tokensOut"`
	TokensAvoided uint64     `json:"tokensAvoided"`
	Searches      uint64     `json:"searches"`
	CacheHitPct   uint64     `json:"cacheHitPct"`
	IndexRuns     uint64     `json:"indexRuns"`
	IndexMS       uint64     `json:"indexMs"`
	// ReducedRuns: salidas de comandos que la IA corrió por su cuenta y unicorn achicó.
	ReducedRuns   uint64 `json:"reducedRuns"`
	ReducedTokens uint64 `json:"reducedTokens"`

	msTotal, cacheHit, cacheMiss uint64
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
		TokensOut: p.TokensOut, TokensAvoided: p.TokensAvoided, Searches: p.Searches,
		IndexRuns: p.IndexRuns, IndexMS: p.IndexMS, ReducedRuns: p.ReducedRuns, ReducedTokens: p.ReducedTokens,
		msTotal: p.MSTotal, cacheHit: p.CacheHit, cacheMiss: p.CacheMiss,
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
	s.TokensOut += other.TokensOut
	s.TokensAvoided += other.TokensAvoided
	s.Searches += other.Searches
	s.IndexRuns += other.IndexRuns
	s.IndexMS += other.IndexMS
	s.ReducedRuns += other.ReducedRuns
	s.ReducedTokens += other.ReducedTokens
	s.msTotal += other.msTotal
	s.cacheHit += other.cacheHit
	s.cacheMiss += other.cacheMiss
}

// finish calcula los promedios a partir de los totales.
func (s ProjectStats) finish() ProjectStats {
	if s.Queries > 0 {
		s.AvgMS = s.msTotal / s.Queries
	}
	if lookups := s.cacheHit + s.cacheMiss; lookups > 0 {
		s.CacheHitPct = s.cacheHit * 100 / lookups
	}
	return s
}
