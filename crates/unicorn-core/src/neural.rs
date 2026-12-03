//! Motor semántico (potion, siempre): configuración, vía perezosa sobre los mejores
//! candidatos léxicos y fusión RRF con el ranking léxico.
//!
//! La búsqueda léxica produce los candidatos; solo los K mejores pasan por el
//! modelo, en un lote, con caché por hash y un tope de tiempo. Nunca se
//! vectoriza el repositorio entero. Si falta el modelo, queda el léxico con un aviso.
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use model2vec_rs::model::StaticModel;
use serde::Deserialize;
use xxhash_rust::xxh3::xxh3_128;

use crate::semantic::{self, EmbedEngine, VectorCache};
use crate::{Query, Ranked, Relevance, Retrieved, Route, fuse};

/// Candidatos léxicos que pasan por el modelo (`semantic_candidates`).
pub const DEFAULT_CANDIDATES: usize = 30;
/// Tope de tiempo de la fase semántica en segundos (`semantic_timeout_s`).
pub const DEFAULT_TIMEOUT_S: f64 = 15.0;
/// Ventanas de `semantic_candidates` como máximo cuando se pide llenar la etapa alta.
pub const MAX_WINDOWS: usize = 3;
/// Similitud coseno desde la que un candidato cuenta como "alta" (calibrada con potion en el
/// paso 03 de `unicorn-salida-por-etapas`).
pub const HIGH_SIMILARITY: f32 = 0.5;

/// Pesos de un modelo potion.
const POTION_WEIGHTS: &str = "model.safetensors";
/// Carpeta del modelo potion, bajo `<home>`.
pub const POTION_DIR: &str = "models/potion-code-16m-v2";
/// Tokens máximos por texto en potion (los candidatos son cortos).
const POTION_MAX_TOKENS: usize = 256;
const POTION_BATCH: usize = 256;

#[derive(Default, Debug)]
pub struct NeuralOptions {
    /// Ordena solo por similitud (evaluación).
    pub semantic_only: bool,
    /// Carpeta potion dada a mano (evaluación).
    pub embed_model: Option<PathBuf>,
    /// Sin motor semántico (consultas de identificadores o regex, o la línea de base de `eval`).
    pub lexical_only: bool,
    /// Texto que se vectoriza como consulta; por defecto, el de la consulta léxica.
    pub semantic_query: Option<String>,
    /// Candidatos de similitud alta que se buscan: si la primera ventana no los da, se vectoriza
    /// la siguiente, hasta [`MAX_WINDOWS`]. `None` = una sola ventana.
    pub fill: Option<usize>,
}

/// `~/.unicorn`: la carpeta padre de `bin/`, donde está el binario.
pub fn installation_home() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let bin = exe.parent()?;
    (bin.file_name()? == "bin")
        .then(|| bin.parent().map(Path::to_path_buf))
        .flatten()
}

/// `config.toml` del instalador (opcional): ajustes del motor semántico.
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub semantic_candidates: usize,
    pub semantic_timeout_s: f64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            semantic_candidates: DEFAULT_CANDIDATES,
            semantic_timeout_s: DEFAULT_TIMEOUT_S,
        }
    }
}

impl Config {
    /// `<home>/config.toml`; sin él, los valores por defecto.
    pub fn load() -> Result<Self> {
        let Some(path) = installation_home().map(|h| h.join("config.toml")) else {
            return Ok(Self::default());
        };
        if !path.try_exists()? {
            return Ok(Self::default());
        }
        Self::parse(&std::fs::read_to_string(&path)?)
            .with_context(|| format!("configuración inválida en {}", path.display()))
    }

    pub fn parse(text: &str) -> Result<Self> {
        let cfg: Self = toml::from_str(text)?;
        if cfg.semantic_candidates == 0
            || cfg.semantic_timeout_s.is_nan()
            || cfg.semantic_timeout_s <= 0.0
        {
            bail!("semantic_candidates y semantic_timeout_s deben ser mayores que 0");
        }
        Ok(cfg)
    }

    fn timeout(&self) -> Duration {
        Duration::try_from_secs_f64(self.semantic_timeout_s).unwrap_or(Duration::from_secs(15))
    }
}

/// Carpeta del modelo: la dada a mano o `<home>/models/potion-code-16m-v2`.
fn potion_dir(manual: Option<&Path>) -> Result<PathBuf> {
    const INSTALL: &str = "ejecuta el instalador o indica --embed-model";
    let dir = match (manual, installation_home()) {
        (Some(dir), _) => dir.to_path_buf(),
        (None, Some(home)) => home.join(POTION_DIR),
        (None, None) => bail!("falta el modelo potion; {INSTALL}"),
    };
    if !dir.join(POTION_WEIGHTS).is_file() {
        bail!("falta el modelo potion en {}; {INSTALL}", dir.display());
    }
    Ok(dir)
}

/// Línea `SEMANTIC: potion` de `unicorn admin status`.
pub fn semantic_status() -> String {
    match (Config::load(), potion_dir(None)) {
        (Err(e), _) => format!("SEMANTIC: potion (config inválida: {e:#})\n"),
        (Ok(_), Err(e)) => format!("SEMANTIC: potion sin modelo ({e:#})\n"),
        (Ok(_), Ok(dir)) => format!("SEMANTIC: potion ({})\n", dir.display()),
    }
}

/// Dónde vive la caché de vectores: junto al índice (`.unicorn/`), o en el
/// `.unicorn/` de la ruta buscada si no hay índice. Garantiza `.gitignore`.
pub fn cache_path(q: &Query) -> Result<PathBuf> {
    Ok(crate::index::state_dir(q)?.join(semantic::CACHE_FILE))
}

pub(crate) struct Potion {
    model: StaticModel,
    id: Vec<u8>,
    dim: usize,
}

impl Potion {
    pub(crate) fn load(dir: &Path) -> Result<Self> {
        let weights = dir.join(POTION_WEIGHTS);
        let meta =
            std::fs::metadata(&weights).with_context(|| format!("falta {}", weights.display()))?;
        let modified = meta
            .modified()?
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let id = format!(
            "potion|{}|{}|{modified}",
            dir.file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
            meta.len()
        );
        let model = StaticModel::from_pretrained(dir, None, None, None)
            .map_err(|e| anyhow::anyhow!("no se pudo cargar {}: {e:#}", dir.display()))?;
        let dim = model.encode_single("a").len();
        Ok(Self {
            model,
            id: xxh3_128(id.as_bytes()).to_le_bytes().to_vec(),
            dim,
        })
    }
}

impl EmbedEngine for Potion {
    fn model_id(&self) -> Vec<u8> {
        self.id.clone()
    }
    fn dim(&self) -> usize {
        self.dim
    }
    fn embed_query(&self, query: &str) -> Result<Vec<f32>> {
        Ok(self.model.encode_single(query))
    }
    /// Estático y casi instantáneo: no consulta el tope de tiempo.
    fn embed_documents(&self, texts: &[String], _: Instant) -> Result<Vec<Vec<f32>>> {
        Ok(self
            .model
            .encode_with_args(texts, Some(POTION_MAX_TOKENS), POTION_BATCH))
    }
}

/// Similitud de cada texto con `query` (potion); `None` si falta el modelo o falla. La usan la
/// extracción de párrafos y el orden de los resultados web.
pub fn similarities(query: &str, texts: &[String]) -> Option<Vec<Option<f32>>> {
    let cfg = Config::load().ok()?;
    let deadline = Instant::now() + cfg.timeout();
    let cache_file = crate::index::temp_state_dir().join(semantic::CACHE_FILE);
    let mut cache = VectorCache::open(&cache_file).ok()?;
    let engine = Potion::load(&potion_dir(None).ok()?).ok()?;
    let scored = semantic::score_texts(&engine, &mut cache, query, texts, deadline).ok()?;
    (!scored.timed_out).then_some(scored.scores)
}

/// Recuperación léxica reordenada por potion. Sin modelo: el léxico, con el aviso `SEMANTIC:`
/// (o error si la evaluación pidió el motor explícitamente).
pub fn retrieve(q: &Query, options: &NeuralOptions) -> Result<Retrieved> {
    let cfg = Config::load()?;
    let semantic_only = options.semantic_only;
    let mut lexical = q.clone();
    if semantic_only {
        // Los candidatos salen de la vía de texto; el modelo solo los reordena.
        lexical.mode = Some(crate::Mode::Text);
    }
    let mut result = crate::retrieve(&lexical)?;
    if options.lexical_only || (!semantic_only && result.route != Route::Text) {
        return Ok(result);
    }
    let query = options.semantic_query.as_deref().unwrap_or(&q.text);
    let deadline = Instant::now() + cfg.timeout();
    let enrich = |result: &mut Retrieved| -> Result<()> {
        let engine = Potion::load(&potion_dir(options.embed_model.as_deref())?)?;
        let mut cache = VectorCache::open(&cache_path(q)?)?;
        apply_embeddings(
            result,
            query,
            &engine,
            &mut cache,
            cfg.semantic_candidates,
            options.fill,
            semantic_only,
            deadline,
        )
    };
    if let Err(e) = enrich(&mut result) {
        if semantic_only || options.embed_model.is_some() {
            return Err(e);
        }
        result.warnings.push(format!("SEMANTIC: {e:#}"));
    }
    Ok(result)
}

/// RRF entre el ranking léxico y el semántico (mismo peso).
pub(crate) fn merge(lexical: Vec<Ranked>, semantic: Vec<Ranked>) -> Vec<Ranked> {
    use std::collections::{HashMap, HashSet};
    let mut rows: Vec<Ranked> = Vec::new();
    let mut ids = HashMap::new();
    let mut signals = Vec::new();
    for list in [lexical, semantic] {
        let mut ranking = Vec::new();
        let mut seen = HashSet::new();
        for row in list {
            let c = &row.candidate;
            let key = (c.origin.path().to_owned(), c.start_line(), c.end_line());
            let id = *ids.entry(key).or_insert_with(|| {
                rows.push(row);
                rows.len() - 1
            });
            if seen.insert(id) {
                ranking.push(id);
            }
        }
        signals.push(fuse::Signal {
            ranking,
            weight: 1.0,
        });
    }
    let scores = fuse::rrf(rows.len(), &signals);
    let best = scores.iter().copied().fold(0.0_f32, f32::max);
    let mut ranked: Vec<_> = rows.into_iter().zip(scores).collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
    ranked
        .into_iter()
        .take(crate::retrieve::MAX_CANDIDATES)
        .map(|(mut row, score)| {
            // Preserve the absolute relevance scale while carrying RRF into MMR.
            row.score = (row.score + score / best) * 0.5;
            row.relevance = Relevance::from_score(row.score);
            row
        })
        .collect()
}

pub(crate) fn set_score(row: &mut Ranked, score: f32) {
    row.score = score;
    row.relevance = Relevance::from_score(score);
}

/// Reordena los `k` mejores candidatos léxicos por similitud y los fusiona con
/// el ranking léxico (o, con `semantic_only`, los ordena solo por similitud).
/// Si vence `deadline` deja el resultado léxico con el aviso `SEMANTIC: timeout`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_embeddings(
    result: &mut Retrieved,
    query: &str,
    engine: &dyn EmbedEngine,
    cache: &mut VectorCache,
    k: usize,
    fill: Option<usize>,
    semantic_only: bool,
    deadline: Instant,
) -> Result<()> {
    if result.ranked.is_empty() || k == 0 {
        return Ok(());
    }
    // ventanas de `k`: la siguiente solo si todavía faltan candidatos de similitud alta
    let windows = if fill.is_some() { MAX_WINDOWS } else { 1 };
    let mut hits: Vec<Ranked> = vec![];
    let mut done = 0;
    for window in 0..windows {
        let end = result.ranked.len().min(done + k);
        if done >= end {
            break;
        }
        let texts: Vec<String> = result.ranked[done..end]
            .iter()
            .map(|r| semantic::candidate_text(&r.candidate))
            .collect();
        let scored = semantic::score_texts(engine, cache, query, &texts, deadline)?;
        if scored.timed_out {
            // la primera ventana sin terminar: queda el léxico; después, lo ya medido
            if window == 0 {
                result.warnings.push("SEMANTIC: timeout".into());
                return Ok(());
            }
            break;
        }
        hits.extend(
            result.ranked[done..end]
                .iter()
                .zip(&scored.scores)
                .filter_map(|(row, score)| {
                    let mut row = row.clone();
                    set_score(&mut row, (*score)?.clamp(0.0, 1.0));
                    Some(row)
                }),
        );
        done = end;
        let high = hits.iter().filter(|r| r.score >= HIGH_SIMILARITY).count();
        if fill.is_none_or(|want| high >= want) || Instant::now() >= deadline {
            break;
        }
    }
    result.similar = hits
        .iter()
        .filter(|r| r.score >= HIGH_SIMILARITY)
        .map(|r| {
            let c = &r.candidate;
            (c.origin.path().to_owned(), c.start_line(), c.end_line())
        })
        .collect();
    hits.sort_by(|a, b| b.score.total_cmp(&a.score));
    if semantic_only {
        result.route = Route::Semantic;
        result.ranked = hits;
    } else {
        result.route = Route::Hybrid;
        result.ranked = merge(std::mem::take(&mut result.ranked), hits);
    }
    result.files_found = result.files_found.max(
        result
            .ranked
            .iter()
            .map(|r| r.candidate.origin.path())
            .collect::<std::collections::HashSet<_>>()
            .len(),
    );
    result.low_confidence = result
        .ranked
        .first()
        .is_none_or(|r| r.score < crate::MEDIUM_SCORE);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Candidate, Origin};

    fn row(path: &str, score: f32) -> Ranked {
        Ranked {
            candidate: Candidate {
                origin: Origin::local(path, 1, 5),
                content: format!("content of {path}"),
                symbol: None,
                kind: None,
                matches: vec![],
                signature: None,
                name_match: false,
                decl_line: 1,
                members: vec![],
            },
            score,
            relevance: Relevance::from_score(score),
            present: vec![],
            boost: 0.0,
        }
    }

    fn retrieved(paths: &[&str]) -> Retrieved {
        Retrieved {
            ranked: paths.iter().map(|p| row(p, 0.8)).collect(),
            ..Retrieved::default()
        }
    }

    fn paths(r: &Retrieved) -> Vec<&str> {
        r.ranked.iter().map(|r| r.candidate.origin.path()).collect()
    }

    /// Motor falso: la similitud de un texto con la consulta la dicta `rank`.
    struct Fake {
        sleep: Duration,
    }

    impl EmbedEngine for Fake {
        fn model_id(&self) -> Vec<u8> {
            b"fake".to_vec()
        }
        fn dim(&self) -> usize {
            2
        }
        fn embed_query(&self, _: &str) -> Result<Vec<f32>> {
            Ok(vec![1.0, 0.0])
        }
        fn embed_documents(&self, texts: &[String], deadline: Instant) -> Result<Vec<Vec<f32>>> {
            let mut out = Vec::new();
            for t in texts {
                if Instant::now() >= deadline {
                    break;
                }
                std::thread::sleep(self.sleep);
                // "z.rs" se parece más a la consulta que "a.rs"
                let angle = if t.starts_with("z.rs") { 0.1_f32 } else { 1.2 };
                out.push(vec![angle.cos(), angle.sin()]);
            }
            Ok(out)
        }
    }

    fn cache() -> VectorCache {
        VectorCache::open(Path::new(":memory:")).unwrap()
    }

    fn far() -> Instant {
        Instant::now() + Duration::from_secs(60)
    }

    #[test]
    fn merge_fuses_both_rankings() {
        let lexical = vec![row("a.rs", 0.9), row("b.rs", 0.8), row("z.rs", 0.7)];
        let semantic = vec![row("z.rs", 0.9), row("a.rs", 0.5)];
        let merged = merge(lexical, semantic);
        let order: Vec<_> = merged.iter().map(|r| r.candidate.origin.path()).collect();
        // a.rs es 1.º y 2.º; z.rs 3.º y 1.º; b.rs solo está en el léxico
        assert_eq!(order, ["a.rs", "z.rs", "b.rs"]);
        assert!(merged.iter().all(|r| (0.0..=1.0).contains(&r.score)));
    }

    #[test]
    fn hybrid_reorders_top_k_and_marks_route() {
        let mut result = retrieved(&["a.rs", "b.rs", "z.rs"]);
        apply_embeddings(
            &mut result,
            "q",
            &Fake {
                sleep: Duration::ZERO,
            },
            &mut cache(),
            30,
            None,
            false,
            far(),
        )
        .unwrap();
        assert_eq!(result.route, Route::Hybrid);
        // z.rs era 3.º en el léxico y 1.º por similitud: sube al 2.º puesto
        assert_eq!(paths(&result)[..2], ["a.rs", "z.rs"]);
        assert_eq!(result.ranked.len(), 3);
    }

    #[test]
    fn semantic_only_orders_by_similarity_and_limits_to_k() {
        let mut result = retrieved(&["a.rs", "b.rs", "z.rs"]);
        apply_embeddings(
            &mut result,
            "q",
            &Fake {
                sleep: Duration::ZERO,
            },
            &mut cache(),
            2,
            None,
            true,
            far(),
        )
        .unwrap();
        assert_eq!(result.route, Route::Semantic);
        // z.rs quedó fuera de los K=2 candidatos: nunca se vectoriza
        assert_eq!(paths(&result).len(), 2);
        assert!(!paths(&result).contains(&"z.rs"));
    }

    /// Motor falso que cuenta los lotes: solo "z.rs" se parece a la consulta.
    struct Counting {
        calls: std::cell::Cell<usize>,
    }

    impl EmbedEngine for Counting {
        fn model_id(&self) -> Vec<u8> {
            b"counting".to_vec()
        }
        fn dim(&self) -> usize {
            2
        }
        fn embed_query(&self, _: &str) -> Result<Vec<f32>> {
            Ok(vec![1.0, 0.0])
        }
        fn embed_documents(&self, texts: &[String], _: Instant) -> Result<Vec<Vec<f32>>> {
            self.calls.set(self.calls.get() + 1);
            Ok(texts
                .iter()
                .map(|t| {
                    let angle = if t.starts_with("z.rs") { 0.1_f32 } else { 1.2 };
                    vec![angle.cos(), angle.sin()]
                })
                .collect())
        }
    }

    fn windows(paths: &[&str], fill: Option<usize>) -> (usize, Retrieved) {
        let mut result = retrieved(paths);
        let engine = Counting {
            calls: std::cell::Cell::new(0),
        };
        apply_embeddings(
            &mut result,
            "q",
            &engine,
            &mut cache(),
            2,
            fill,
            false,
            far(),
        )
        .unwrap();
        (engine.calls.get(), result)
    }

    #[test]
    fn windows_continue_until_enough_high_candidates() {
        // sin `fill`: una sola ventana, como siempre
        assert_eq!(windows(&["a.rs", "b.rs", "c.rs", "z.rs"], None).0, 1);
        // la primera ventana ya trae uno alto: no hace falta otra
        assert_eq!(windows(&["z.rs", "a.rs", "b.rs", "c.rs"], Some(1)).0, 1);
        // el alto está en la 2.ª ventana: se vectoriza y queda marcado como similar
        let (calls, r) = windows(&["a.rs", "b.rs", "z.rs", "c.rs"], Some(1));
        assert_eq!(calls, 2);
        assert_eq!(r.similar.len(), 1);
        assert_eq!(r.similar[0].0, "z.rs");
        // como máximo 3 ventanas: z.rs en el 7.º puesto nunca se mide
        let (calls, r) = windows(
            &["a.rs", "b.rs", "c.rs", "d.rs", "e.rs", "f.rs", "z.rs"],
            Some(1),
        );
        assert_eq!(calls, MAX_WINDOWS);
        assert!(r.similar.is_empty());
    }

    #[test]
    fn timeout_returns_lexical_result_with_warning() {
        let mut result = retrieved(&["a.rs", "b.rs", "z.rs"]);
        let deadline = Instant::now() + Duration::from_millis(40);
        let mut cache = cache();
        apply_embeddings(
            &mut result,
            "q",
            &Fake {
                sleep: Duration::from_millis(30),
            },
            &mut cache,
            30,
            None,
            false,
            deadline,
        )
        .unwrap();
        assert_eq!(result.warnings, ["SEMANTIC: timeout"]);
        assert_eq!(paths(&result), ["a.rs", "b.rs", "z.rs"]);
        assert_eq!(result.route, Route::Text);
    }

    #[test]
    #[ignore = "requiere ~/.unicorn/models/potion-code-16m-v2"]
    fn potion_real_model_embeds() {
        let home = std::env::var("USERPROFILE")
            .or_else(|_| std::env::var("HOME"))
            .unwrap();
        let dir = Path::new(&home).join(".unicorn/models/potion-code-16m-v2");
        let engine = Potion::load(&dir).unwrap();
        assert_eq!(engine.dim(), 256);
        let docs = vec![
            "fn parse_config(path: &str)".to_string(),
            "struct Cat".to_string(),
        ];
        let vecs = engine
            .embed_documents(&docs, Instant::now() + Duration::from_secs(5))
            .unwrap();
        let q = engine.embed_query("parse configuration file").unwrap();
        let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>();
        assert!(dot(&q, &vecs[0]) > dot(&q, &vecs[1]));
    }

    #[test]
    fn config_defaults_and_values() {
        let cfg = Config::parse("").unwrap();
        assert_eq!(cfg.semantic_candidates, 30);
        let cfg = Config::parse("semantic_candidates = 10\nsemantic_timeout_s = 5\n").unwrap();
        assert_eq!((cfg.semantic_candidates, cfg.semantic_timeout_s), (10, 5.0));
        assert!(Config::parse("semantic = \"qwen\"").is_err());
        assert!(Config::parse("semantic_candidates = 0").is_err());
    }
}
