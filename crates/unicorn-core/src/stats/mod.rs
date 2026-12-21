//! Estadísticas locales de uso (`unicorn stats`), sin telemetría: solo números por proyecto en
//! `<carpeta de usuario>/stats.json`. No se guardan consultas ni código; de cada consulta queda
//! una huella de sus palabras (o, en una lectura, de sus archivos), en hashes, para saber si la
//! siguiente es parecida.
//!
//! El ahorro se mide en cada llamada contra el crudo: lo que la herramienta habría dado sin
//! recortar, que quien arma la salida ya tiene en memoria ([`usage`]).
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::tokens::tokens_for;

mod fingerprint;
mod measure;
mod project;
mod store;
mod usage;

pub use fingerprint::{fingerprint, similar};
pub use measure::note_cache;
pub(crate) use measure::{current_fingerprint, measure, note_memory, note_page, note_raw};
pub use project::{BUCKETS_MS, Project, SAME_SEARCH_SECS};
pub use store::{file, load_from, update_in};
pub use usage::{Kind, Usage};

/// `UNICORN_STATS=0` desactiva el registro (benchmarks, o quien no lo quiera).
pub const ENV: &str = "UNICORN_STATS";

/// El archivo entero.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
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
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "dev-log", derive(Serialize))]
pub struct Sample {
    pub root: PathBuf,
    pub ms: u64,
    pub files: usize,
    pub parts: usize,
    pub chars_out: usize,
    pub kind: Kind,
    /// Caracteres que habría dado la herramienta sin recortar.
    pub raw_chars: usize,
    pub fingerprint: Vec<u32>,
    pub cache_hit: u64,
    pub cache_miss: u64,
    /// Para la memoria de archivos: archivos que mostró una búsqueda (relativos a `cwd`), los
    /// que sugirió la línea `often used with` y los que se leyeron.
    pub shown: Vec<String>,
    pub suggested: Vec<String>,
    pub opened: Vec<String>,
}

impl Sample {
    /// Lo que identifica la búsqueda en curso. En una lectura son los archivos leídos: pedir el
    /// resto de un archivo cortado es otro intento y no vuelve a sumar su crudo. En lo demás,
    /// las palabras.
    fn search_key(&self) -> Vec<u32> {
        match self.kind {
            Kind::Read | Kind::Document if !self.opened.is_empty() => {
                fingerprint::of_paths(&self.opened)
            }
            _ => self.fingerprint.clone(),
        }
    }
}

/// `false` con `UNICORN_STATS=0`.
pub fn enabled() -> bool {
    std::env::var(ENV).map_or(true, |v| v.trim() != "0")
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

/// Suma una consulta al proyecto de `sample`.
pub fn apply(stats: &mut Stats, sample: &Sample, now: u64) {
    let key = sample.search_key();
    let p = stats.project(&sample.root, now);
    let same = p.continues_search(&key, now);
    let raw = p.track_search(same, usage::raw_tokens(sample.raw_chars));
    let out = tokens_for(sample.chars_out) as u64;
    p.kinds.entry(sample.kind).or_default().record(raw, out);
    p.last = now;
    p.last_words = key;
    p.queries += 1;
    p.record_ms(sample.ms);
    p.files += sample.files as u64;
    p.parts += sample.parts as u64;
    p.cache_hit += sample.cache_hit;
    p.cache_miss += sample.cache_miss;
}

/// Aplica `change` a `stats.json`. Nunca falla: si no se puede, no se registra.
fn update(change: impl FnOnce(&mut Stats)) {
    if !enabled() {
        return;
    }
    if let Some(path) = file() {
        update_in(&path, change);
    }
}

/// Registra una consulta.
pub fn record(sample: &Sample) {
    update(|s| apply(s, sample, crate::walk::unix_now()));
}

/// Registra una actualización del índice de `root`.
pub fn record_index(root: &Path, ms: u64) {
    update(|s| {
        let p = s.project(root, crate::walk::unix_now());
        p.index_runs += 1;
        p.index_ms += ms;
    });
}

/// Registra la salida de un comando que la IA corrió por su cuenta y el hook achicó: `before` y
/// `after` son exactos (tokens), sin tope ni regla de búsqueda.
pub fn record_reduced(root: &Path, before: u64, after: u64) {
    update(|s| {
        let p = s.project(root, crate::walk::unix_now());
        p.kinds.entry(Kind::Hook).or_default().record(before, after);
    });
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

    /// Una lectura de `root` con huella `fp`: 10 ms, 2 archivos, 3 fragmentos, 240 caracteres
    /// entregados (100 tokens) de 2400 crudos (1000 tokens) y un acierto de caché.
    fn query(root: &str, fp: &[u32]) -> Sample {
        Sample {
            root: PathBuf::from(root),
            ms: 10,
            files: 2,
            parts: 3,
            chars_out: 240,
            kind: Kind::Read,
            raw_chars: 2400,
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
        let timed = |fp, ms| Sample {
            ms,
            ..query("/p", fp)
        };
        apply(&mut s, &timed(&[1, 2], 30), 1000);
        apply(&mut s, &timed(&[1, 2, 3], 150), 1010);
        apply(&mut s, &timed(&[2, 3], 40), 1020);
        apply(&mut s, &timed(&[9], 10), 1030);
        let p = &s.projects["/p"];
        assert_eq!((p.queries, p.searches, p.tries_cur), (4, 2, 1));
        assert_eq!(p.tries_range(), (1, 3));
        assert_eq!((p.files, p.parts, p.cache_hit), (8, 12, 4));
        // dos búsquedas: el crudo cuenta una vez por búsqueda y lo entregado, siempre
        let read = p.kinds[&Kind::Read];
        assert_eq!((read.calls, read.raw, read.out), (4, 2000, 400));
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
    fn reading_the_rest_of_a_cut_file_does_not_count_its_raw_twice() {
        let mut s = Stats::default();
        let read = |path: &str, raw_chars, chars_out| Sample {
            raw_chars,
            chars_out,
            opened: vec![path.to_owned()],
            ..query("/p", &[])
        };
        // el archivo entero (1000 tokens) cortado en 400; después el resto (600)
        apply(&mut s, &read("src/a.rs", 2400, 960), 100);
        apply(&mut s, &read("src\\a.rs", 1440, 1440), 110);
        let usage = s.projects["/p"].kinds[&Kind::Read];
        assert_eq!((usage.raw, usage.out, usage.saved()), (1000, 1000, 0));
        // otro archivo es otra lectura
        apply(&mut s, &read("src/b.rs", 2400, 240), 120);
        let p = &s.projects["/p"];
        assert_eq!((p.searches, p.kinds[&Kind::Read].raw), (2, 2000));
    }

    #[test]
    fn totals_merge_projects_their_kinds_and_searches_in_progress() {
        let mut s = Stats::default();
        apply(&mut s, &query("/a", &[1]), 100);
        apply(&mut s, &query("/a", &[1]), 101);
        apply(&mut s, &query("/a", &[1]), 102);
        apply(
            &mut s,
            &Sample {
                kind: Kind::Document,
                ..query("/b", &[2])
            },
            50,
        );
        let t = s.total();
        assert_eq!((t.queries, t.searches, t.since, t.last), (4, 2, 50, 102));
        // /a lleva 3 intentos en curso y /b 1: cuentan para el mínimo y el máximo
        assert_eq!(t.tries_range(), (1, 3));
        assert_eq!(t.tries_cur, 0);
        assert_eq!(
            (t.kinds[&Kind::Read].calls, t.kinds[&Kind::Document].calls),
            (3, 1)
        );
        assert_eq!(t.usage().raw, 2000);
        // el índice solo (sin consultas) también da `since`
        s.project(Path::new("/c"), 0).index_runs = 1;
        assert_eq!(s.total().since, 50);
    }

    #[test]
    fn the_hook_is_exact_and_never_a_query() {
        let mut s = Stats::default();
        let p = s.project(Path::new("/p"), 1);
        p.kinds.entry(Kind::Hook).or_default().record(9000, 300);
        assert_eq!(p.usage().saved(), 8700);
        assert_eq!((p.queries, p.queries_usage().calls), (0, 0));
    }

    #[test]
    fn the_file_never_keeps_query_text() {
        let dir = TempPath::new("stats-text");
        let path = dir.join("stats.json");
        let s = query("/p", &fingerprint(["secret_token_name"]));
        assert!(update_in(&path, |st| apply(st, &s, 1)));
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("secret"), "{text}");
        assert!(text.contains(r#""kinds":{"read":{"calls":1"#), "{text}");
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
