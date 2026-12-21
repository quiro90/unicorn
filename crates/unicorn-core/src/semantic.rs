//! Reordenamiento semántico perezoso: solo los mejores candidatos léxicos se
//! vectorizan, en un lote, con caché por hash del texto y un tope de tiempo.
//! El motor (Blink) se enchufa por el rasgo `EmbedEngine`.
use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, params};
use xxhash_rust::xxh3::xxh3_128;

use crate::Candidate;

/// Nombre del archivo de la caché dentro de `.unicorn/`.
pub const CACHE_FILE: &str = "semantic.db";
/// Texto corto por candidato (ruta + símbolo + firma + primeras líneas no vacías,
/// ~40–64 tokens). El motor recorta además a 256 tokens.
const BODY_LINES: usize = 2;
const BODY_CHARS: usize = 160;
/// Tope del cuerpo cuando se toman las líneas alrededor de las coincidencias.
const AROUND_CHARS: usize = 320;
const SIGNATURE_CHARS: usize = 160;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS semantic_v2_vectors (
    model     BLOB NOT NULL,
    dim       INTEGER NOT NULL,
    digest    BLOB NOT NULL,
    embedding BLOB NOT NULL CHECK (length(embedding) = dim * 4),
    PRIMARY KEY (model, dim, digest)
) WITHOUT ROWID;
";

/// Motor de embeddings. `embed_documents` puede devolver menos vectores que
/// textos (un prefijo) si se vence `deadline`.
pub trait EmbedEngine {
    /// Identifica el modelo concreto en la caché.
    fn model_id(&self) -> Vec<u8>;
    fn dim(&self) -> usize;
    fn embed_query(&self, query: &str) -> Result<Vec<f32>>;
    fn embed_documents(&self, texts: &[String], deadline: Instant) -> Result<Vec<Vec<f32>>>;
}

/// Texto que representa a un candidato: ruta, símbolo, firma y las primeras
/// líneas del fragmento (donde suele estar la documentación).
pub fn candidate_text(c: &Candidate) -> String {
    let mut text = c.origin.path().to_owned();
    if let Some(symbol) = &c.symbol {
        text.push('\n');
        text.push_str(c.kind.as_deref().unwrap_or("symbol"));
        text.push(' ');
        text.push_str(symbol);
    }
    if let Some(signature) = &c.signature {
        text.push('\n');
        text.extend(signature.chars().take(SIGNATURE_CHARS));
    }
    let lines: Vec<&str> = c
        .content
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let (picked, max_chars): (Vec<&str>, usize) = match around_matches(&lines, &c.matches) {
        Some(picked) => (picked, AROUND_CHARS),
        None => (lines.iter().take(BODY_LINES).copied().collect(), BODY_CHARS),
    };
    let mut body = String::new();
    for line in picked {
        if body.len() + line.len() > max_chars {
            body.extend(line.chars().take(max_chars.saturating_sub(body.len())));
            break;
        }
        body.push_str(line);
        body.push('\n');
    }
    text.push('\n');
    text.push_str(body.trim_end());
    text
}

/// La primera línea y cada línea con un término coincidente, con una vecina a cada lado (en
/// prosa o en una función larga, lo que responde suele estar en el medio). `None` si ningún
/// término aparece después de las primeras líneas.
fn around_matches<'a>(lines: &[&'a str], matches: &[String]) -> Option<Vec<&'a str>> {
    let terms: Vec<String> = matches
        .iter()
        .map(|m| m.to_lowercase())
        .filter(|m| m.len() >= 2)
        .collect();
    if terms.is_empty() || lines.len() <= BODY_LINES {
        return None;
    }
    let mut keep = vec![false; lines.len()];
    keep[0] = true;
    let mut found = false;
    for (i, line) in lines.iter().enumerate().skip(BODY_LINES) {
        let lower = line.to_lowercase();
        if terms.iter().any(|t| lower.contains(t.as_str())) {
            found = true;
            for k in keep.iter_mut().take(i + 2).skip(i - 1) {
                *k = true;
            }
        }
    }
    found.then(|| {
        lines
            .iter()
            .zip(&keep)
            .filter(|(_, k)| **k)
            .map(|(l, _)| *l)
            .collect()
    })
}

pub fn digest(text: &str) -> [u8; 16] {
    xxh3_128(text.as_bytes()).to_le_bytes()
}

/// Caché de vectores por (modelo, dimensión, hash del texto).
pub struct VectorCache {
    conn: Connection,
}

impl VectorCache {
    /// Abre (o crea) la caché. La carpeta se crea si falta: sin ella SQLite no abre, y quien
    /// pide vectores seguiría sin ellos en silencio (notas de la memoria sin Blink).
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .with_context(|| format!("cannot create {}", dir.display()))?;
        }
        let conn = Connection::open(path)
            .with_context(|| format!("cannot open the cache {}", path.display()))?;
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.execute_batch(SCHEMA)?;
        Ok(Self { conn })
    }

    pub fn get(&self, model: &[u8], dim: usize, digest: &[u8]) -> Result<Option<Vec<f32>>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT embedding FROM semantic_v2_vectors WHERE model = ?1 AND dim = ?2 AND digest = ?3",
        )?;
        let mut rows = stmt.query(params![model, dim, digest])?;
        let Some(row) = rows.next()? else {
            return Ok(None);
        };
        let blob = row.get_ref(0)?.as_blob()?;
        ensure!(
            blob.len() == dim * 4,
            "cached vector with an invalid dimension"
        );
        Ok(Some(
            blob.as_chunks::<4>()
                .0
                .iter()
                .map(|b| f32::from_le_bytes(*b))
                .collect(),
        ))
    }

    pub fn put(&mut self, model: &[u8], dim: usize, items: &[([u8; 16], &[f32])]) -> Result<()> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare_cached(
                "INSERT OR REPLACE INTO semantic_v2_vectors VALUES (?1, ?2, ?3, ?4)",
            )?;
            for (digest, vector) in items {
                let bytes: Vec<u8> = vector.iter().flat_map(|x| x.to_le_bytes()).collect();
                stmt.execute(params![model, dim, digest.as_slice(), bytes])?;
            }
        }
        tx.commit()?;
        Ok(())
    }
}

#[derive(Debug, Default)]
pub struct Scored {
    /// Coseno de cada candidato con la consulta; `None` si no llegó a vectorizarse (o la
    /// consulta está vacía).
    pub scores: Vec<Option<f32>>,
    /// Vector de cada texto, de norma 1 (para comparar textos entre sí: TextRank, MMR).
    pub vectors: Vec<Option<Vec<f32>>>,
    pub cached: usize,
    pub computed: usize,
    pub timed_out: bool,
}

pub(crate) fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn norm(v: &[f32]) -> f32 {
    dot(v, v).sqrt()
}

/// Similitud de la consulta con cada texto: lo ya cacheado se reutiliza y lo
/// que falta se calcula en un lote. Los vectores nuevos se guardan aunque el
/// lote venza el tope de tiempo.
pub fn score_texts(
    engine: &dyn EmbedEngine,
    cache: &mut VectorCache,
    query: &str,
    texts: &[String],
    deadline: Instant,
) -> Result<Scored> {
    let model = engine.model_id();
    let dim = engine.dim();
    let digests: Vec<_> = texts.iter().map(|t| digest(t)).collect();
    let mut vectors: HashMap<[u8; 16], Vec<f32>> = HashMap::new();
    let mut missing: Vec<usize> = Vec::new();
    for (i, d) in digests.iter().enumerate() {
        if vectors.contains_key(d) {
            continue;
        }
        match cache.get(&model, dim, d)? {
            Some(v) => {
                vectors.insert(*d, v);
            }
            None => {
                if !missing.iter().any(|&m| digests[m] == *d) {
                    missing.push(i);
                }
            }
        }
    }
    let cached = vectors.len();
    crate::stats::note_cache(cached, 0);
    let mut out = Scored {
        cached,
        ..Scored::default()
    };
    if !missing.is_empty() {
        let batch: Vec<String> = missing.iter().map(|&i| texts[i].clone()).collect();
        let computed = engine.embed_documents(&batch, deadline)?;
        ensure!(
            computed.len() <= batch.len() && computed.iter().all(|v| v.len() == dim),
            "the engine returned invalid vectors"
        );
        out.timed_out = computed.len() < batch.len();
        out.computed = computed.len();
        crate::stats::note_cache(0, computed.len());
        let items: Vec<_> = missing
            .iter()
            .zip(&computed)
            .map(|(&i, v)| (digests[i], v.as_slice()))
            .collect();
        cache.put(&model, dim, &items)?;
        for (&i, v) in missing.iter().zip(computed) {
            vectors.insert(digests[i], v);
        }
    }
    if out.timed_out {
        out.scores = vec![None; texts.len()];
        out.vectors = vec![None; texts.len()];
        return Ok(out);
    }
    out.vectors = digests
        .iter()
        .map(|d| {
            let v = vectors.get(d)?;
            let n = norm(v);
            (n.is_finite() && n > 0.0).then(|| v.iter().map(|x| x / n).collect())
        })
        .collect();
    if query.trim().is_empty() {
        out.scores = vec![None; texts.len()];
        return Ok(out);
    }
    let query = engine.embed_query(query)?;
    let query_norm = norm(&query);
    ensure!(
        query_norm.is_finite() && query_norm > 0.0,
        "invalid query vector"
    );
    out.scores = digests
        .iter()
        .map(|d| {
            let v = vectors.get(d)?;
            let n = norm(v);
            (n.is_finite() && n > 0.0).then(|| dot(&query, v) / (query_norm * n))
        })
        .collect();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Origin;
    use std::cell::{Cell, RefCell};

    /// Motor falso: el vector de un texto depende de su longitud; cada
    /// documento "tarda" `step` y el tope se comprueba antes de cada uno.
    struct Fake {
        calls: RefCell<Vec<String>>,
        step: Duration,
        queries: Cell<usize>,
    }

    impl Fake {
        fn new(step: Duration) -> Self {
            Self {
                calls: RefCell::new(Vec::new()),
                step,
                queries: Cell::new(0),
            }
        }
    }

    fn vector(text: &str) -> Vec<f32> {
        let n = text.len() as f32;
        vec![n, 1.0, 0.5, 0.0]
    }

    impl EmbedEngine for Fake {
        fn model_id(&self) -> Vec<u8> {
            b"fake".to_vec()
        }
        fn dim(&self) -> usize {
            4
        }
        fn embed_query(&self, query: &str) -> Result<Vec<f32>> {
            self.queries.set(self.queries.get() + 1);
            Ok(vector(query))
        }
        fn embed_documents(&self, texts: &[String], deadline: Instant) -> Result<Vec<Vec<f32>>> {
            let mut out = Vec::new();
            for t in texts {
                if Instant::now() >= deadline {
                    break;
                }
                std::thread::sleep(self.step);
                self.calls.borrow_mut().push(t.clone());
                out.push(vector(t));
            }
            Ok(out)
        }
    }

    fn cache() -> VectorCache {
        VectorCache::open(Path::new(":memory:")).unwrap()
    }

    #[test]
    fn the_cache_creates_its_missing_folder() {
        let tmp = crate::test_util::TempPath::new("semantic-cache-folder");
        let path = tmp.join("tmp").join("vectors.db");
        assert!(VectorCache::open(&path).is_ok());
        assert!(path.is_file());
    }

    fn texts(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    fn far() -> Instant {
        Instant::now() + Duration::from_secs(60)
    }

    #[test]
    fn cache_hits_by_hash_and_recomputes_only_changed() {
        let engine = Fake::new(Duration::ZERO);
        let mut cache = cache();
        let first =
            score_texts(&engine, &mut cache, "q", &texts(&["a", "bb", "ccc"]), far()).unwrap();
        assert_eq!((first.cached, first.computed), (0, 3));
        assert!(!first.timed_out);
        let second =
            score_texts(&engine, &mut cache, "q", &texts(&["a", "bb", "ccc"]), far()).unwrap();
        assert_eq!((second.cached, second.computed), (3, 0));
        assert_eq!(engine.calls.borrow().len(), 3);
        // un texto modificado cambia el hash: solo ese se recalcula
        let third = score_texts(
            &engine,
            &mut cache,
            "q",
            &texts(&["a", "bb", "dddd"]),
            far(),
        )
        .unwrap();
        assert_eq!((third.cached, third.computed), (2, 1));
        assert_eq!(engine.calls.borrow().last().unwrap(), "dddd");
        assert_eq!(first.scores[0], second.scores[0]);
    }

    #[test]
    fn cache_is_keyed_by_model_and_dimension() {
        let mut cache = cache();
        cache
            .put(b"m1", 2, &[(digest("x"), &[1.0, 0.0][..])])
            .unwrap();
        assert!(cache.get(b"m1", 2, &digest("x")).unwrap().is_some());
        assert!(cache.get(b"m2", 2, &digest("x")).unwrap().is_none());
        assert!(cache.get(b"m1", 3, &digest("x")).unwrap().is_none());
        assert!(cache.get(b"m1", 2, &digest("y")).unwrap().is_none());
    }

    #[test]
    fn duplicate_texts_are_computed_once() {
        let engine = Fake::new(Duration::ZERO);
        let mut cache = cache();
        let s = score_texts(&engine, &mut cache, "q", &texts(&["a", "a", "b"]), far()).unwrap();
        assert_eq!(s.computed, 2);
        assert_eq!(s.scores[0], s.scores[1]);
    }

    #[test]
    fn timeout_keeps_computed_vectors_and_reports() {
        let engine = Fake::new(Duration::from_millis(30));
        let mut cache = cache();
        let items = texts(&["a", "bb", "ccc", "dddd", "eeeee"]);
        let deadline = Instant::now() + Duration::from_millis(50);
        let s = score_texts(&engine, &mut cache, "q", &items, deadline).unwrap();
        assert!(s.timed_out);
        assert!(s.computed >= 1 && s.computed < items.len());
        assert!(s.scores.iter().all(Option::is_none));
        assert_eq!(engine.queries.get(), 0);
        // lo calculado quedó en caché: el reintento solo completa lo que faltó
        let retry = score_texts(&engine, &mut cache, "q", &items, far()).unwrap();
        assert!(!retry.timed_out);
        assert_eq!(retry.cached, s.computed);
        assert_eq!(retry.cached + retry.computed, items.len());
        assert!(retry.scores.iter().all(Option::is_some));
    }

    #[test]
    fn candidate_text_has_path_symbol_signature_and_head() {
        let c = Candidate {
            origin: Origin::local("src/a.rs", 1, 100),
            content: (0..100).map(|i| format!("line {i}\n")).collect(),
            symbol: Some("run".into()),
            kind: Some("function".into()),
            matches: vec![],
            signature: Some("fn run()".into()),
            name_match: false,
            decl_line: 1,
            members: vec![],
        };
        let t = candidate_text(&c);
        assert!(t.starts_with("src/a.rs\nfunction run\nfn run()\nline 0"));
        assert!(t.contains("line 1") && !t.contains("line 2"));
    }

    #[test]
    fn candidate_text_takes_the_lines_around_the_matches() {
        let content: String = (0..40)
            .map(|i| match i {
                25 => "the draft model proposes tokens\n".to_owned(),
                _ => format!("line {i}\n"),
            })
            .collect();
        let c = Candidate {
            origin: Origin::local("docs/guide.md", 1, 40),
            content,
            symbol: None,
            kind: None,
            matches: vec!["draft".into()],
            signature: None,
            name_match: false,
            decl_line: 1,
            members: vec![],
        };
        let t = candidate_text(&c);
        assert!(t.contains("line 0\n"), "{t}");
        assert!(
            t.contains("line 24\nthe draft model proposes tokens\nline 26"),
            "{t}"
        );
        assert!(!t.contains("line 1\n"), "{t}");
    }
}
