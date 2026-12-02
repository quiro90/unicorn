//! Evaluación de recuperación: Recall@k, Precision@k, MRR y nDCG@k sobre la
//! lista clasificada completa (antes de los límites de `build_context`).
//!
//! Definiciones (ganancia binaria):
//! - Un fragmento "acierta" una entrada relevante si es del mismo archivo y,
//!   cuando la entrada tiene `lines`, los rangos se solapan.
//! - Recall@k: entradas relevantes acertadas por algún fragmento del top-k / total.
//! - Precision@k: fragmentos del top-k que aciertan alguna entrada / min(k, resultados).
//! - MRR: 1 / rango del primer fragmento que acierta (en toda la lista).
//! - nDCG@k: solo el primer fragmento que cubre una entrada aún no cubierta
//!   gana 1; ideal = min(entradas, k) unos al principio.
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::Ranked;

#[derive(Debug, Clone, Deserialize)]
pub struct EvalFile {
    pub root: String,
    pub queries: Vec<EvalQuery>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EvalQuery {
    pub id: String,
    pub query: String,
    /// Solo estos archivos o carpetas (sintaxis de `.gitignore`).
    #[serde(default)]
    pub include: Vec<String>,
    /// Fuera estos archivos o carpetas.
    #[serde(default)]
    pub exclude: Vec<String>,
    pub relevant: Vec<Relevant>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Relevant {
    /// Relativa a `root`.
    pub path: String,
    /// `[inicio, fin]` 1-based inclusivo; sin él vale cualquier fragmento del archivo.
    #[serde(default)]
    pub lines: Option<[u32; 2]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Metrics {
    pub recall: f64,
    pub precision: f64,
    pub mrr: f64,
    pub ndcg: f64,
}

/// Ruta absoluta normalizada léxicamente, con `/` (y minúsculas en Windows).
pub fn canonical(p: &Path) -> String {
    let abs = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    let mut out = PathBuf::new();
    for c in abs.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    let s = out.to_string_lossy().replace('\\', "/");
    if cfg!(windows) { s.to_lowercase() } else { s }
}

/// Entradas relevantes con su ruta ya canónica (`root` + `path`).
pub fn resolve_relevant(root: &Path, relevant: &[Relevant]) -> Vec<(String, Option<[u32; 2]>)> {
    relevant
        .iter()
        .map(|r| (canonical(&root.join(&r.path)), r.lines))
        .collect()
}

/// Para cada fragmento, índices de las entradas relevantes que acierta.
pub fn hits_for(ranked: &[Ranked], relevant: &[(String, Option<[u32; 2]>)]) -> Vec<Vec<usize>> {
    ranked
        .iter()
        .map(|r| {
            let c = &r.candidate;
            let path = canonical(Path::new(&c.origin.path()));
            relevant
                .iter()
                .enumerate()
                .filter(|(_, (p, lines))| {
                    *p == path
                        && lines.is_none_or(|[a, b]| c.start_line() <= b && c.end_line() >= a)
                })
                .map(|(i, _)| i)
                .collect()
        })
        .collect()
}

/// Métricas a partir de los aciertos por fragmento (en orden de ranking).
pub fn metrics(hits: &[Vec<usize>], n_relevant: usize, k: usize) -> Metrics {
    let mut covered = vec![false; n_relevant];
    let mut covered_in_k = 0usize;
    let mut hit_frags_in_k = 0usize;
    let mut dcg = 0.0f64;
    let mut mrr = 0.0f64;
    for (i, h) in hits.iter().enumerate() {
        if h.is_empty() {
            continue;
        }
        if mrr == 0.0 {
            mrr = 1.0 / (i as f64 + 1.0);
        }
        if i >= k {
            continue;
        }
        hit_frags_in_k += 1;
        let mut gained = false;
        for &j in h {
            if !covered[j] {
                covered[j] = true;
                covered_in_k += 1;
                gained = true;
            }
        }
        if gained {
            dcg += 1.0 / (i as f64 + 2.0).log2();
        }
    }
    let idcg: f64 = (0..n_relevant.min(k))
        .map(|i| 1.0 / (i as f64 + 2.0).log2())
        .sum();
    let denom = k.min(hits.len());
    Metrics {
        recall: if n_relevant == 0 {
            0.0
        } else {
            covered_in_k as f64 / n_relevant as f64
        },
        precision: if denom == 0 {
            0.0
        } else {
            hit_frags_in_k as f64 / denom as f64
        },
        mrr,
        ndcg: if idcg == 0.0 { 0.0 } else { dcg / idcg },
    }
}

/// Percentil por rango más cercano (`p` en 0..=100) sobre valores sin ordenar.
pub fn percentile(values: &[f64], p: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut v = values.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let rank = ((p / 100.0) * v.len() as f64).ceil() as usize;
    v[rank.clamp(1, v.len()) - 1]
}

#[derive(Debug, Clone, Serialize)]
pub struct QueryReport {
    pub id: String,
    pub query: String,
    pub relevant: usize,
    #[serde(flatten)]
    pub metrics: Metrics,
    /// Rango (1-based) del primer acierto en la lista completa.
    pub first_hit_rank: Option<usize>,
    pub candidates: usize,
    /// Tokens estimados de la salida entregada.
    pub tokens: usize,
    /// Latencia de `search` tal como se ejecuta (recuperar, aplicar límites y
    /// renderizar), sin el arranque del proceso.
    pub latency_ms: f64,
    /// Ranking completo que necesitan las métricas: recuperar y puntuar los
    /// aciertos de toda la lista, antes de los límites.
    pub ranking_ms: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Summary {
    pub queries: usize,
    pub k: usize,
    pub recall: f64,
    pub precision: f64,
    pub mrr: f64,
    pub ndcg: f64,
    pub tokens: f64,
    pub latency_mean_ms: f64,
    pub latency_p50_ms: f64,
    pub latency_p95_ms: f64,
    pub total_ms: f64,
    pub ranking_mean_ms: f64,
    pub ranking_p50_ms: f64,
    pub ranking_p95_ms: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub schema_version: u32,
    pub summary: Summary,
    pub queries: Vec<QueryReport>,
}

pub fn summarize(queries: Vec<QueryReport>, k: usize) -> Report {
    let n = queries.len();
    let mean = |f: &dyn Fn(&QueryReport) -> f64| {
        if n == 0 {
            0.0
        } else {
            queries.iter().map(f).sum::<f64>() / n as f64
        }
    };
    let lat: Vec<f64> = queries.iter().map(|q| q.latency_ms).collect();
    let ranking: Vec<f64> = queries.iter().map(|q| q.ranking_ms).collect();
    let summary = Summary {
        queries: n,
        k,
        recall: mean(&|q| q.metrics.recall),
        precision: mean(&|q| q.metrics.precision),
        mrr: mean(&|q| q.metrics.mrr),
        ndcg: mean(&|q| q.metrics.ndcg),
        tokens: mean(&|q| q.tokens as f64),
        latency_mean_ms: mean(&|q| q.latency_ms),
        latency_p50_ms: percentile(&lat, 50.0),
        latency_p95_ms: percentile(&lat, 95.0),
        total_ms: lat.iter().sum(),
        ranking_mean_ms: mean(&|q| q.ranking_ms),
        ranking_p50_ms: percentile(&ranking, 50.0),
        ranking_p95_ms: percentile(&ranking, 95.0),
    };
    Report {
        schema_version: 1,
        summary,
        queries,
    }
}

pub fn render_report_json(r: &Report) -> String {
    serde_json::to_string_pretty(r).unwrap_or_else(|_| "{}".into())
}

pub fn render_report_compact(r: &Report) -> String {
    let k = r.summary.k;
    let mut out = format!(
        "{:<14} {:>3} {:>7} {:>7} {:>6} {:>7} {:>6} {:>7} {:>8}\n",
        "id",
        "rel",
        format!("R@{k}"),
        format!("P@{k}"),
        "MRR",
        format!("nDCG@{k}"),
        "tok",
        "ms",
        "rank_ms"
    );
    let row = |id: &str, rel: String, m: [f64; 4], tok: f64, ms: [f64; 2]| {
        format!(
            "{:<14} {:>3} {:>7.2} {:>7.2} {:>6.2} {:>7.2} {:>6.0} {:>7.1} {:>8.1}\n",
            id, rel, m[0], m[1], m[2], m[3], tok, ms[0], ms[1]
        )
    };
    for q in &r.queries {
        out += &row(
            &q.id,
            q.relevant.to_string(),
            [
                q.metrics.recall,
                q.metrics.precision,
                q.metrics.mrr,
                q.metrics.ndcg,
            ],
            q.tokens as f64,
            [q.latency_ms, q.ranking_ms],
        );
    }
    let s = &r.summary;
    out += &row(
        "MEAN",
        String::new(),
        [s.recall, s.precision, s.mrr, s.ndcg],
        s.tokens,
        [s.latency_mean_ms, s.ranking_mean_ms],
    );
    out += &format!(
        "queries={} search latency p50={:.1}ms p95={:.1}ms total={:.1}ms\n",
        s.queries, s.latency_p50_ms, s.latency_p95_ms, s.total_ms
    );
    out += &format!(
        "ranking for metrics (full list, before limits) p50={:.1}ms p95={:.1}ms\n",
        s.ranking_p50_ms, s.ranking_p95_ms
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Candidate, Origin, Relevance};

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} != {b}");
    }

    // 2 relevantes; fragmentos 1 y 4 aciertan la 0, el 3 acierta la 1.
    fn sample() -> Vec<Vec<usize>> {
        vec![vec![], vec![0], vec![], vec![1], vec![0]]
    }

    #[test]
    fn metrics_k3_by_hand() {
        let m = metrics(&sample(), 2, 3);
        close(m.recall, 0.5); // solo la entrada 0 entra en el top-3
        close(m.precision, 1.0 / 3.0);
        close(m.mrr, 0.5);
        // DCG = 1/log2(3); IDCG = 1 + 1/log2(3)
        let d = 1.0 / 3f64.log2();
        close(m.ndcg, d / (1.0 + d));
    }

    #[test]
    fn metrics_k4_by_hand() {
        let m = metrics(&sample(), 2, 4);
        close(m.recall, 1.0);
        close(m.precision, 0.5);
        close(m.mrr, 0.5);
        let d = 1.0 / 3f64.log2() + 1.0 / 5f64.log2();
        close(m.ndcg, d / (1.0 + 1.0 / 3f64.log2()));
    }

    #[test]
    fn mrr_uses_full_list_beyond_k() {
        let hits = vec![vec![], vec![], vec![], vec![0]];
        let m = metrics(&hits, 1, 2);
        close(m.recall, 0.0);
        close(m.precision, 0.0);
        close(m.ndcg, 0.0);
        close(m.mrr, 0.25);
    }

    #[test]
    fn perfect_and_empty() {
        let m = metrics(&[vec![0], vec![1]], 2, 10);
        close(m.recall, 1.0);
        close(m.precision, 1.0); // 2 de min(10, 2)
        close(m.mrr, 1.0);
        close(m.ndcg, 1.0);
        let e = metrics(&[], 2, 10);
        assert_eq!((e.recall, e.precision, e.mrr, e.ndcg), (0.0, 0.0, 0.0, 0.0));
    }

    #[test]
    fn duplicate_hits_do_not_inflate_ndcg() {
        // dos fragmentos aciertan la misma entrada: el segundo no suma ganancia
        let m = metrics(&[vec![0], vec![0]], 1, 5);
        close(m.ndcg, 1.0);
        close(m.recall, 1.0);
        close(m.precision, 1.0);
    }

    #[test]
    fn percentile_nearest_rank() {
        let v = [4.0, 1.0, 3.0, 2.0];
        close(percentile(&v, 50.0), 2.0);
        close(percentile(&v, 95.0), 4.0);
        close(percentile(&[7.0], 95.0), 7.0);
        close(percentile(&[], 50.0), 0.0);
    }

    fn ranked(path: &str, a: u32, b: u32) -> Ranked {
        Ranked {
            candidate: Candidate {
                origin: Origin::local(path, a, b),
                content: String::new(),
                symbol: None,
                kind: None,
                matches: vec![],
                signature: None,
                name_match: false,
                decl_line: a,
                members: vec![],
            },
            score: 0.5,
            relevance: Relevance::Medium,
            present: vec![],
            boost: 0.0,
        }
    }

    #[test]
    fn hits_match_path_and_line_overlap() {
        let root = std::env::current_dir().unwrap();
        let rel = resolve_relevant(
            &root,
            &[
                Relevant {
                    path: "src/a.rs".into(),
                    lines: Some([10, 20]),
                },
                Relevant {
                    path: "b.md".into(),
                    lines: None,
                },
            ],
        );
        let r = vec![
            ranked("src/a.rs", 1, 9),   // no solapa
            ranked("src/a.rs", 20, 30), // solapa en el borde
            ranked("./b.md", 50, 60),   // sin lines: cualquiera
            ranked("src/c.rs", 10, 20), // otro archivo
        ];
        let h = hits_for(&r, &rel);
        assert_eq!(h, vec![vec![], vec![0], vec![1], vec![]]);
    }

    #[test]
    fn summary_means() {
        let q = |id: &str, r: f64, ms: f64| QueryReport {
            id: id.into(),
            query: String::new(),
            relevant: 1,
            metrics: Metrics {
                recall: r,
                precision: 0.0,
                mrr: r,
                ndcg: r,
            },
            first_hit_rank: None,
            candidates: 0,
            tokens: 100,
            latency_ms: ms,
            ranking_ms: ms * 2.0,
        };
        let rep = summarize(vec![q("a", 1.0, 10.0), q("b", 0.0, 30.0)], 10);
        close(rep.summary.recall, 0.5);
        close(rep.summary.latency_p50_ms, 10.0);
        close(rep.summary.latency_p95_ms, 30.0);
        close(rep.summary.total_ms, 40.0);
        assert!(render_report_compact(&rep).contains("MEAN"));
    }
}
