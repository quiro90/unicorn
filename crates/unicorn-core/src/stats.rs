//! Estadísticas locales de uso (`unicorn admin stats`), sin telemetría: solo números por
//! proyecto en `<carpeta de usuario>/stats.json`. No se guardan consultas ni código; de cada
//! consulta queda una huella de sus palabras (hashes) para saber si la siguiente es parecida.
//!
//! Son aproximadas a propósito: la escritura es leer, sumar, escribir a un temporal y
//! renombrar encima. Si dos ejecuciones se pisan, o el archivo no se puede leer, se pierde esa
//! actualización y nunca lo acumulado.
use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use crate::tokens::tokens_for;

/// `UNICORN_STATS=0` desactiva el registro (benchmarks, o quien no lo quiera).
pub const ENV: &str = "UNICORN_STATS";
const FILE: &str = "stats.json";
const VERSION: u32 = 1;
/// Hashes que se guardan de las palabras de una consulta.
const FINGERPRINT: usize = 8;
/// Una consulta parecida dentro de este tiempo es otro intento de la misma búsqueda.
pub const SAME_SEARCH_SECS: u64 = 10 * 60;
/// Límite superior (ms) de cada rango del histograma de tiempos; el último rango es "más".
pub const BUCKETS_MS: [u64; 15] = [
    1, 2, 5, 10, 20, 50, 100, 200, 500, 1_000, 2_000, 5_000, 10_000, 20_000, 30_000,
];

/// Lo acumulado de un proyecto.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    /// Primera y última consulta (segundos desde 1970).
    pub since: u64,
    pub last: u64,
    pub queries: u64,
    pub ms_total: u64,
    pub ms_hist: [u64; 16],
    pub files: u64,
    pub parts: u64,
    pub tokens_out: u64,
    pub tokens_avoided: u64,
    pub searches: u64,
    pub tries_min: u32,
    pub tries_max: u32,
    pub tries_cur: u32,
    pub last_words: Vec<u32>,
    pub cache_hit: u64,
    pub cache_miss: u64,
    pub index_runs: u64,
    pub index_ms: u64,
    /// Salidas de comandos que la IA corrió por su cuenta y Unicorn achicó (hook post-ejecución).
    pub reduced_runs: u64,
    pub reduced_tokens: u64,
}

/// El menor de dos valores donde 0 es "sin dato" (primera consulta, mínimo de intentos).
fn min_set<T: Ord + Default>(a: T, b: T) -> T {
    let zero = T::default();
    match (a, b) {
        (a, b) if a == zero => b,
        (a, b) if b == zero => a,
        (a, b) => a.min(b),
    }
}

impl Project {
    /// Intentos por búsqueda: mínimo y máximo, contando la búsqueda en curso.
    pub fn tries_range(&self) -> (u32, u32) {
        (
            min_set(self.tries_min, self.tries_cur),
            self.tries_max.max(self.tries_cur),
        )
    }

    /// Cierra la búsqueda en curso: sus intentos pasan al mínimo y al máximo.
    fn close_search(&mut self) {
        (self.tries_min, self.tries_max) = self.tries_range();
        self.tries_cur = 0;
    }

    /// p95 aproximado (ms): el límite del rango donde se llega al 95 % de las consultas.
    pub fn p95_ms(&self) -> Option<u64> {
        let total: u64 = self.ms_hist.iter().sum();
        if total == 0 {
            return None;
        }
        let goal = total.saturating_mul(95).div_ceil(100);
        let mut seen = 0;
        for (i, n) in self.ms_hist.iter().enumerate() {
            seen += n;
            if seen >= goal {
                return Some(BUCKETS_MS.get(i).copied().unwrap_or(u64::MAX));
            }
        }
        None
    }

    /// Suma `other` (para el total de `--all`). Las búsquedas en curso de los dos se cierran.
    fn add(&mut self, other: &Project) {
        self.since = min_set(self.since, other.since);
        self.last = self.last.max(other.last);
        self.queries += other.queries;
        self.ms_total += other.ms_total;
        for (a, b) in self.ms_hist.iter_mut().zip(other.ms_hist) {
            *a += b;
        }
        self.files += other.files;
        self.parts += other.parts;
        self.tokens_out += other.tokens_out;
        self.tokens_avoided += other.tokens_avoided;
        self.searches += other.searches;
        self.close_search();
        let (min, max) = other.tries_range();
        self.tries_min = min_set(self.tries_min, min);
        self.tries_max = self.tries_max.max(max);
        self.cache_hit += other.cache_hit;
        self.cache_miss += other.cache_miss;
        self.index_runs += other.index_runs;
        self.index_ms += other.index_ms;
        self.reduced_runs += other.reduced_runs;
        self.reduced_tokens += other.reduced_tokens;
    }
}

/// El archivo entero.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stats {
    pub v: u32,
    pub projects: BTreeMap<String, Project>,
}

impl Stats {
    /// La suma de todos los proyectos.
    pub fn total(&self) -> Project {
        let mut t = Project::default();
        for p in self.projects.values() {
            t.add(p);
        }
        t
    }

    /// El proyecto de `root`, creado si hace falta con `since = now`.
    fn project(&mut self, root: &Path, now: u64) -> &mut Project {
        let p = self.projects.entry(key(root)).or_default();
        if p.since == 0 {
            p.since = now;
        }
        p
    }
}

/// Lo que se mide de una consulta.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sample {
    pub root: PathBuf,
    pub ms: u64,
    pub files: usize,
    pub parts: usize,
    pub chars_out: usize,
    /// Tamaño (bytes) del archivo del primer resultado de la etapa alta; 0 si no hay.
    pub top_bytes: u64,
    pub fingerprint: Vec<u32>,
    pub cache_hit: u64,
    pub cache_miss: u64,
    /// Para la memoria de archivos: archivos que mostró una búsqueda (relativos a `cwd`), los
    /// que sugirió la línea `often used with` y los que se leyeron.
    pub shown: Vec<String>,
    pub suggested: Vec<String>,
    pub opened: Vec<String>,
}

/// `false` con `UNICORN_STATS=0`.
pub fn enabled() -> bool {
    std::env::var(ENV).map_or(true, |v| v.trim() != "0")
}

/// `<carpeta de usuario>/stats.json`; `None` sin carpeta de usuario.
pub fn file() -> Option<PathBuf> {
    crate::index::user_dir().map(|d| d.join(FILE))
}

/// Raíz del proyecto de `cwd`: desde ahí hacia arriba, la primera carpeta con
/// `.unicorn/index.db` o `.git`; si no hay ninguna, `cwd`.
pub fn project_root(cwd: &Path) -> PathBuf {
    let cwd = crate::index::absolute(cwd);
    let found = cwd.ancestors().find(|d| {
        d.join(crate::index::DIR_NAME).join("index.db").is_file() || d.join(".git").exists()
    });
    found.map_or_else(|| cwd.clone(), Path::to_path_buf)
}

/// Clave de un proyecto en el archivo.
pub fn key(root: &Path) -> String {
    root.to_string_lossy().replace('\\', "/")
}

// ---- huella de palabras ----

/// Hasta [`FINGERPRINT`] hashes de las raíces de `text`, ordenados. Nunca el texto.
pub fn fingerprint<'a>(texts: impl IntoIterator<Item = &'a str>) -> Vec<u32> {
    let mut roots: HashSet<String> = HashSet::new();
    for t in texts {
        for token in crate::tokenize::fold_tokens(t) {
            if token.chars().count() < 2 || crate::tokenize::is_stopword(&token) {
                continue;
            }
            roots.extend(crate::expand::stem_keys(&token));
        }
    }
    let mut hashes: Vec<u32> = roots
        .iter()
        .map(|r| xxhash_rust::xxh3::xxh3_64(r.as_bytes()) as u32)
        .collect();
    hashes.sort_unstable();
    hashes.dedup();
    hashes.truncate(FINGERPRINT);
    hashes
}

/// `new` es parecida a `prev` si comparte al menos la mitad de sus raíces. Dos consultas sin
/// palabras también cuentan como parecidas.
pub fn similar(prev: &[u32], new: &[u32]) -> bool {
    if new.is_empty() || prev.is_empty() {
        return new.is_empty() && prev.is_empty();
    }
    let shared = new.iter().filter(|h| prev.contains(h)).count();
    shared * 2 >= new.len()
}

// ---- lo que se anota durante una consulta ----
//
// `measure` abre una anotación por hilo mientras corre la consulta y la cierra al terminar.
// Adentro, los strikes leen la huella (`current_fingerprint`) y las páginas de `run/page.rs`
// anotan lo que mostraron (`note_page`). Se anota en vez de devolverlo porque el texto pasa por
// `run_in`, `local` y `web` antes de llegar acá, y devolverlo cambiaría todas esas firmas solo
// para las estadísticas. Lo que no anota (texto tal cual, errores, web) cuenta 0 archivos y 0
// fragmentos; fuera de `measure`, anotar no hace nada.

#[derive(Debug, Default)]
struct Call {
    fingerprint: Vec<u32>,
    files: usize,
    parts: usize,
    top: Option<String>,
    shown: Vec<String>,
    suggested: Vec<String>,
}

thread_local! {
    static CALL: RefCell<Option<Call>> = const { RefCell::new(None) };
}

/// Aciertos y fallos de caché de todo el proceso; cada consulta toma la diferencia.
static CACHE_HIT: AtomicU64 = AtomicU64::new(0);
static CACHE_MISS: AtomicU64 = AtomicU64::new(0);

/// Anota aciertos y fallos de una caché (vectores o fuentes web).
pub fn note_cache(hit: usize, miss: usize) {
    CACHE_HIT.fetch_add(hit as u64, Ordering::Relaxed);
    CACHE_MISS.fetch_add(miss as u64, Ordering::Relaxed);
}

fn cache_counts() -> (u64, u64) {
    (
        CACHE_HIT.load(Ordering::Relaxed),
        CACHE_MISS.load(Ordering::Relaxed),
    )
}

/// Lo que mostró una página: archivos, fragmentos de la etapa alta y el archivo del primero.
/// La última anotación de la consulta gana.
pub(crate) fn note_page(files: usize, parts: usize, top: Option<&str>) {
    CALL.with(|c| {
        if let Some(call) = c.borrow_mut().as_mut() {
            call.files = files;
            call.parts = parts;
            call.top = top.map(str::to_owned);
        }
    });
}

/// Archivos que mostró una búsqueda y los que sugirió la memoria (para la memoria de archivos).
pub(crate) fn note_memory(shown: Vec<String>, suggested: Vec<String>) {
    CALL.with(|c| {
        if let Some(call) = c.borrow_mut().as_mut() {
            call.shown = shown;
            call.suggested = suggested;
        }
    });
}

/// Huella de la consulta en curso (para los strikes); vacía fuera de una consulta.
pub(crate) fn current_fingerprint() -> Vec<u32> {
    CALL.with(|c| {
        c.borrow()
            .as_ref()
            .map(|call| call.fingerprint.clone())
            .unwrap_or_default()
    })
}

/// Mide una consulta: `f` corre con la huella anotada y devuelve el texto; el resultado trae
/// lo medido (sin escribir nada).
pub(crate) fn measure<T>(
    cwd: &Path,
    fingerprint: Vec<u32>,
    text_of: impl Fn(&T) -> usize,
    f: impl FnOnce() -> anyhow::Result<T>,
) -> anyhow::Result<(T, Sample)> {
    let started = std::time::Instant::now();
    let cache_before = cache_counts();
    let previous = CALL.with(|c| {
        c.borrow_mut().replace(Call {
            fingerprint: fingerprint.clone(),
            ..Call::default()
        })
    });
    let result = f();
    let call = CALL.with(|c| std::mem::replace(&mut *c.borrow_mut(), previous));
    let out = result?;
    let ms = started.elapsed().as_millis() as u64;
    let call = call.unwrap_or_default();
    let cache_after = cache_counts();
    let top_bytes = call
        .top
        .as_deref()
        .and_then(|p| std::fs::metadata(cwd.join(p)).ok())
        .filter(std::fs::Metadata::is_file)
        .map_or(0, |m| m.len());
    let sample = Sample {
        root: project_root(cwd),
        ms,
        files: call.files,
        parts: call.parts,
        chars_out: text_of(&out),
        top_bytes,
        fingerprint,
        cache_hit: cache_after.0.saturating_sub(cache_before.0),
        cache_miss: cache_after.1.saturating_sub(cache_before.1),
        shown: call.shown,
        suggested: call.suggested,
        opened: vec![],
    };
    Ok((out, sample))
}

// ---- lectura y escritura ----

/// Lee `stats.json`. `Ok(default)` si no existe; `Err` si existe y no se puede leer (en ese
/// caso no hay que escribir encima).
pub fn load_from(path: &Path) -> std::io::Result<Stats> {
    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).map_err(std::io::Error::other),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Stats::default()),
        Err(e) => Err(e),
    }
}

/// Lee, aplica `change` y escribe con temporal + renombrado. Si algo falla, no toca el archivo.
pub fn update_in(path: &Path, change: impl FnOnce(&mut Stats)) -> bool {
    let Ok(mut stats) = load_from(path) else {
        return false;
    };
    change(&mut stats);
    stats.v = VERSION;
    let Ok(text) = serde_json::to_string(&stats) else {
        return false;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = path.with_extension(format!("json.{}.tmp", std::process::id()));
    if std::fs::write(&tmp, text).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    if std::fs::rename(&tmp, path).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    true
}

/// Suma una consulta al proyecto de `sample`.
pub fn apply(stats: &mut Stats, sample: &Sample, now: u64) {
    let p = stats.project(&sample.root, now);
    let same_search = p.queries > 0
        && !sample.fingerprint.is_empty()
        && now.saturating_sub(p.last) < SAME_SEARCH_SECS
        && similar(&p.last_words, &sample.fingerprint);
    let out_tokens = tokens_for(sample.chars_out) as u64;
    if same_search {
        p.tries_cur += 1;
    } else {
        p.close_search();
        p.searches += 1;
        p.tries_cur = 1;
        // estimado conservador: el archivo top entero menos lo entregado, una vez por búsqueda
        let top_tokens = tokens_for(sample.top_bytes as usize) as u64;
        p.tokens_avoided += top_tokens.saturating_sub(out_tokens);
    }
    p.last = now;
    p.last_words = sample.fingerprint.clone();
    p.queries += 1;
    p.ms_total += sample.ms;
    let bucket = BUCKETS_MS
        .iter()
        .position(|&b| sample.ms <= b)
        .unwrap_or(BUCKETS_MS.len());
    p.ms_hist[bucket] += 1;
    p.files += sample.files as u64;
    p.parts += sample.parts as u64;
    p.tokens_out += out_tokens;
    p.cache_hit += sample.cache_hit;
    p.cache_miss += sample.cache_miss;
}

/// Registra una consulta en `stats.json`. Nunca falla: si no se puede, no se registra.
pub fn record(sample: &Sample) {
    if !enabled() {
        return;
    }
    if let Some(path) = file() {
        update_in(&path, |s| apply(s, sample, crate::walk::unix_now()));
    }
}

/// Registra una actualización del índice de `root`.
pub fn record_index(root: &Path, ms: u64) {
    if !enabled() {
        return;
    }
    if let Some(path) = file() {
        update_in(&path, |s| {
            let p = s.project(root, crate::walk::unix_now());
            p.index_runs += 1;
            p.index_ms += ms;
        });
    }
}

/// Registra una salida achicada después de ejecutarse y los tokens que ahorró.
pub fn record_reduced(root: &Path, saved_tokens: u64) {
    if !enabled() {
        return;
    }
    if let Some(path) = file() {
        update_in(&path, |s| {
            let p = s.project(root, crate::walk::unix_now());
            p.reduced_runs += 1;
            p.reduced_tokens += saved_tokens;
        });
    }
}

/// Borra el proyecto `root`, o todo con `None`. `false` si no se pudo escribir.
pub fn reset(root: Option<&Path>) -> bool {
    let Some(path) = file() else {
        return true;
    };
    match root {
        None => match std::fs::remove_file(&path) {
            Ok(()) => true,
            Err(e) => e.kind() == std::io::ErrorKind::NotFound,
        },
        Some(root) => update_in(&path, |s| {
            s.projects.remove(&key(root));
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::TempPath;

    /// Una consulta de `root` con huella `fp`: 10 ms, 2 archivos, 3 fragmentos, 10 caracteres,
    /// un acierto de caché y sin archivo top. Los tests cambian lo que miden.
    fn query(root: &str, fp: &[u32]) -> Sample {
        Sample {
            root: PathBuf::from(root),
            ms: 10,
            files: 2,
            parts: 3,
            chars_out: 10,
            top_bytes: 0,
            fingerprint: fp.to_vec(),
            cache_hit: 1,
            cache_miss: 0,
            shown: vec![],
            suggested: vec![],
            opened: vec![],
        }
    }

    #[test]
    fn queries_add_up_and_similar_ones_are_tries_of_one_search() {
        let mut s = Stats::default();
        // 2400 bytes de archivo top = 1000 tokens; 240 caracteres entregados = 100 tokens
        let top = |fp, ms, top_bytes, chars_out| Sample {
            ms,
            top_bytes,
            chars_out,
            ..query("/p", fp)
        };
        apply(&mut s, &top(&[1, 2], 30, 2400, 240), 1000);
        apply(&mut s, &top(&[1, 2, 3], 150, 2400, 240), 1010);
        apply(&mut s, &top(&[2, 3], 40, 0, 240), 1020);
        apply(&mut s, &top(&[9], 10, 1200, 2400), 1030);
        let p = &s.projects["/p"];
        assert_eq!((p.queries, p.searches, p.tries_cur), (4, 2, 1));
        assert_eq!(p.tries_range(), (1, 3));
        assert_eq!((p.files, p.parts, p.cache_hit), (8, 12, 4));
        // 1000 - 100 en la primera búsqueda; la segunda entregó más que el archivo
        assert_eq!(p.tokens_avoided, 900);
        assert_eq!(p.ms_total, 230);
        assert_eq!(p.p95_ms(), Some(200));
        // pasado el tiempo, una parecida abre otra búsqueda
        apply(&mut s, &query("/p", &[9]), 1030 + SAME_SEARCH_SECS);
        assert_eq!(s.projects["/p"].searches, 3);
    }

    #[test]
    fn queries_without_words_are_always_a_new_search() {
        let mut s = Stats::default();
        apply(&mut s, &query("/p", &[]), 100);
        apply(&mut s, &query("/p", &[]), 101);
        let p = &s.projects["/p"];
        assert_eq!((p.searches, p.tries_range()), (2, (1, 1)));
        assert_eq!(p.since, 100);
    }

    #[test]
    fn closing_a_search_keeps_its_tries() {
        let mut p = Project {
            tries_min: 2,
            tries_max: 4,
            ..Project::default()
        };
        // sin búsqueda en curso no cambia nada
        p.close_search();
        assert_eq!((p.tries_min, p.tries_max, p.tries_cur), (2, 4, 0));
        p.tries_cur = 1;
        p.close_search();
        assert_eq!((p.tries_min, p.tries_max, p.tries_cur), (1, 4, 0));
        p.tries_cur = 6;
        assert_eq!(p.tries_range(), (1, 6));
        assert_eq!((min_set(0, 3), min_set(3, 0), min_set(5, 3)), (3, 3, 3));
    }

    #[test]
    fn totals_merge_projects_and_their_searches_in_progress() {
        let mut s = Stats::default();
        apply(&mut s, &query("/a", &[1]), 100);
        apply(&mut s, &query("/a", &[1]), 101);
        apply(&mut s, &query("/a", &[1]), 102);
        apply(&mut s, &query("/b", &[2]), 50);
        let t = s.total();
        assert_eq!((t.queries, t.searches, t.since, t.last), (4, 2, 50, 102));
        // /a lleva 3 intentos en curso y /b 1: cuentan para el mínimo y el máximo
        assert_eq!(t.tries_range(), (1, 3));
        assert_eq!(t.tries_cur, 0);
        // el índice solo (sin consultas) también da `since`
        s.project(Path::new("/c"), 0).index_runs = 1;
        assert_eq!(s.total().since, 50);
    }

    #[test]
    fn similarity_needs_half_of_the_new_words() {
        assert!(similar(&[1, 2, 3], &[1, 2]));
        assert!(similar(&[1, 2], &[2, 7]));
        assert!(!similar(&[1, 2], &[5, 6, 7]));
        assert!(similar(&[], &[]));
        assert!(!similar(&[], &[1]) && !similar(&[1], &[]));
        // las raíces hacen que una reformulación cuente como parecida
        let a = fingerprint(["decoding batches"]);
        assert!(similar(&a, &fingerprint(["batch decode"])), "{a:?}");
        assert!(!similar(&a, &fingerprint(["parser tokens"])));
        assert!(!a.is_empty() && a.len() <= FINGERPRINT);
    }

    #[test]
    fn writing_is_safe_and_never_keeps_text() {
        let dir = TempPath::new("stats");
        let path = dir.join(FILE);
        let s = query("/p", &fingerprint(["secret_token_name"]));
        assert!(update_in(&path, |st| apply(st, &s, 1)));
        assert!(update_in(&path, |st| apply(st, &s, 2)));
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("secret"), "{text}");
        assert_eq!(load_from(&path).unwrap().projects["/p"].queries, 2);
        // un archivo que no se puede leer no se pisa
        std::fs::write(&path, "{ roto").unwrap();
        assert!(!update_in(&path, |st| apply(st, &s, 3)));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ roto");
    }

    #[test]
    fn subfolders_share_the_project_root() {
        let base = TempPath::new("root");
        let deep = base.join("src").join("a");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::create_dir_all(base.join(".git")).unwrap();
        let root = project_root(&base);
        assert_eq!(project_root(&deep), root);
        assert_eq!(key(&root), key(&crate::index::absolute(&base)));
    }
}
