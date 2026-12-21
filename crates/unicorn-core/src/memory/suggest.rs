//! La línea `-- often used with:` de una búsqueda: archivos que la memoria recuerda junto a lo
//! mostrado, o en los que terminaron búsquedas parecidas, **solo si tienen que ver con la
//! búsqueda actual**. La relación propone; el contenido decide.
//!
//! Corre en caliente: lee la base con una espera corta y, ante cualquier problema, no agrega
//! nada. No levanta el daemon ni escribe la base.
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::store::{self, Store};
use crate::exclude::Exclusions;

/// Espera máxima por la base: si otro proceso escribe, la línea no sale y la respuesta no se
/// demora.
const BUSY: Duration = Duration::from_millis(20);
/// Archivos mostrados de los que se buscan vecinos.
const ANCHORS: usize = 3;
/// Archivos de la línea como mucho, por defecto y en la medición (`[output] often_used_max`).
pub const MAX_SHOWN: usize = 3;
/// Vecinos que se piden por archivo antes de filtrar.
const CANDIDATES: usize = 8;
/// Para sugerirse, un par tiene que haberse visto en al menos 2 commits o turnos, con puntaje
/// mínimo (dos commits de dos archivos o un uso real).
const MIN_SEEN: i64 = 2;
const MIN_SCORE: f64 = 1.0;
/// Una búsqueda tiene que haber terminado en el archivo al menos 2 veces.
const MIN_QUERY_USES: f64 = 2.0;
/// Candidatos que se comprueban como mucho: cada uno cuesta leer y comparar su comienzo.
const MAX_CHECKS: usize = 6;
/// Bytes del candidato que se miran para comprobar que tiene que ver.
const PEEK_BYTES: usize = 4 * 1024;

/// Lo que necesita la sugerencia de la búsqueda en curso.
pub struct Request<'a> {
    pub cwd: &'a Path,
    /// Archivos de la salida, en orden y como se mostraron (relativos a `cwd`).
    pub shown: &'a [String],
    pub fingerprint: &'a [u32],
    /// Texto ya agregado al pie (`-- related:`): lo que nombra no se repite.
    pub also: &'a str,
    /// `true` si la ruta o el texto de un candidato tienen que ver con la búsqueda.
    pub relates: &'a dyn Fn(&str, &str) -> bool,
    /// Lo que no se muestra al explorar: la memoria lo conoce igual, la línea no lo nombra.
    pub exclusions: &'a Exclusions,
    /// Archivos sugeridos como máximo (`[output] often_used_max`); 0 apaga la sugerencia.
    pub max_shown: usize,
    /// Lo que ya se le sugirió a este agente en la ventana de la memoria corta (relativo a la
    /// raíz): no se repite. Anotar lo sugerido ahora es del llamador.
    pub suggested_before: &'a [String],
}

/// La línea y los archivos sugeridos (relativos a `cwd`), o `None`.
pub fn suggestion(req: &Request) -> Option<(String, Vec<String>)> {
    suggestion_in(&super::dir()?, req)
}

fn suggestion_in(dir: &Path, req: &Request) -> Option<(String, Vec<String>)> {
    if req.shown.is_empty() || req.max_shown == 0 {
        return None;
    }
    let store = Store::open_existing(&super::db_path(dir), BUSY)?;
    let root = crate::stats::project_root(req.cwd);
    let key = crate::stats::key(&root);
    let in_output: Vec<String> = super::to_root(&root, req.cwd, req.shown);
    let mut fresh: Vec<String> = Vec::new();
    for candidate in candidates(&store, &key, &in_output, req.fingerprint) {
        if !in_output.contains(&candidate)
            && !req.suggested_before.contains(&candidate)
            && !fresh.contains(&candidate)
            && !req.also.contains(&candidate)
            && !req.exclusions.hides(&root.join(&candidate), false)
        {
            fresh.push(candidate);
        }
    }
    let mut chosen: Vec<String> = Vec::new();
    for candidate in fresh.into_iter().take(MAX_CHECKS.max(req.max_shown)) {
        if chosen.len() == req.max_shown {
            break;
        }
        let path = root.join(&candidate);
        // la ruta alcanza muchas veces; el contenido se lee solo si hace falta
        if path.is_file()
            && ((req.relates)(&candidate, "") || (req.relates)(&candidate, &peek(&path)))
        {
            chosen.push(candidate);
        }
    }
    if chosen.is_empty() {
        return None;
    }

    let shown: Vec<String> = chosen.iter().map(|p| display(&root, req.cwd, p)).collect();
    Some((format!("-- often used with: {}", shown.join(", ")), shown))
}

/// Candidatos en orden: búsquedas parecidas primero (son el acierto más directo), después los
/// vecinos de cada archivo mostrado.
fn candidates(store: &Store, root: &str, shown: &[String], fingerprint: &[u32]) -> Vec<String> {
    let c = store.conn();
    let mut out: Vec<String> = store::by_query(c, root, fingerprint, CANDIDATES)
        .unwrap_or_default()
        .into_iter()
        .filter(|(_, used)| *used >= MIN_QUERY_USES)
        .map(|(p, _)| p)
        .collect();
    for anchor in shown.iter().take(ANCHORS) {
        out.extend(
            store::neighbors(c, root, anchor, CANDIDATES)
                .unwrap_or_default()
                .into_iter()
                .filter(|n| n.seen >= MIN_SEEN && n.score >= MIN_SCORE)
                .map(|n| n.path),
        );
    }
    out
}

/// Para la medición: lo que propondría la memoria a partir de un archivo, con los mismos
/// umbrales y sin la verificación por contenido (en el historial no está la búsqueda).
pub(super) fn candidates_for_eval(
    store: &Store,
    root: &str,
    anchor: &str,
    base: &Path,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in candidates(store, root, &[anchor.to_owned()], &[]) {
        if out.len() == MAX_SHOWN {
            break;
        }
        if c != anchor && !out.contains(&c) && base.join(&c).is_file() {
            out.push(c);
        }
    }
    out
}

/// El comienzo del archivo como texto (para comprobar que tiene que ver).
fn peek(path: &Path) -> String {
    let mut buf = vec![0; PEEK_BYTES];
    let n = std::fs::File::open(path)
        .and_then(|mut f| f.read(&mut buf))
        .unwrap_or(0);
    String::from_utf8_lossy(&buf[..n]).into_owned()
}

/// Ruta para mostrar: relativa a `cwd` si está debajo, si no relativa a la raíz.
fn display(root: &Path, cwd: &Path, rel: &str) -> String {
    let abs: PathBuf = root.join(rel);
    let cwd = crate::index::absolute(cwd);
    abs.strip_prefix(&cwd)
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| rel.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::TempPath;

    /// Proyecto con `auth.rs` (habla de tokens), `ws.rs` y `docs.md` (no), y una memoria donde
    /// los tres se usaron juntos dos veces.
    fn fixture(tmp: &Path) -> (PathBuf, PathBuf) {
        let root = crate::index::absolute(&tmp.join("repo"));
        std::fs::create_dir_all(root.join(".git")).unwrap();
        std::fs::write(root.join("auth.rs"), "fn refresh_token() {}").unwrap();
        std::fs::write(root.join("ws.rs"), "fn connect() {}").unwrap();
        std::fs::write(root.join("docs.md"), "nada").unwrap();
        let dir = tmp.join("memory");
        let mut s = Store::open(&super::super::db_path(&dir)).unwrap();
        let key = crate::stats::key(&root);
        let all: Vec<String> = ["auth.rs", "ws.rs", "docs.md"].map(String::from).to_vec();
        s.write(|c| {
            store::add_use(c, &key, &all, 1)?;
            store::add_use(c, &key, &all, 2)
        })
        .unwrap();
        (root, dir)
    }

    fn mentions_token(path: &str, text: &str) -> bool {
        path.contains("token") || text.contains("token")
    }

    #[test]
    fn only_related_candidates_make_the_line() {
        let tmp = TempPath::new("mem-suggest");
        let (root, dir) = fixture(&tmp);
        let shown = vec!["ws.rs".to_owned()];
        let req = Request {
            cwd: &root,
            shown: &shown,
            fingerprint: &[],
            also: "",
            relates: &mentions_token,
            exclusions: &Exclusions::new(&[], &root),
            max_shown: MAX_SHOWN,
            suggested_before: &[],
        };
        let (line, files) = suggestion_in(&dir, &req).unwrap();
        assert_eq!(line, "-- often used with: auth.rs");
        assert_eq!(files, vec!["auth.rs".to_owned()]);
    }

    #[test]
    fn what_the_agent_was_already_suggested_is_not_repeated() {
        let tmp = TempPath::new("mem-suggest-repeat");
        let (root, dir) = fixture(&tmp);
        let shown = vec!["ws.rs".to_owned()];
        let req = Request {
            cwd: &root,
            shown: &shown,
            fingerprint: &[],
            also: "",
            relates: &mentions_token,
            exclusions: &Exclusions::new(&[], &root),
            max_shown: MAX_SHOWN,
            suggested_before: &[],
        };
        assert!(suggestion_in(&dir, &req).is_some());
        let before = vec!["auth.rs".to_owned()];
        let again = Request {
            suggested_before: &before,
            ..req
        };
        assert!(suggestion_in(&dir, &again).is_none());
    }

    #[test]
    fn an_excluded_file_is_not_suggested() {
        let tmp = TempPath::new("mem-suggest-excluded");
        let (root, dir) = fixture(&tmp);
        let shown = vec!["ws.rs".to_owned()];
        let req = Request {
            cwd: &root,
            shown: &shown,
            fingerprint: &[],
            also: "",
            relates: &mentions_token,
            exclusions: &Exclusions::new(&["auth.rs".to_owned()], &root),
            max_shown: MAX_SHOWN,
            suggested_before: &[],
        };
        assert!(suggestion_in(&dir, &req).is_none());
    }

    #[test]
    fn nothing_without_a_base_or_when_the_file_is_already_shown() {
        let tmp = TempPath::new("mem-suggest-none");
        let (root, dir) = fixture(&tmp);
        let shown = vec!["ws.rs".to_owned(), "auth.rs".to_owned()];
        let req = Request {
            cwd: &root,
            shown: &shown,
            fingerprint: &[],
            also: "",
            relates: &mentions_token,
            exclusions: &Exclusions::new(&[], &root),
            max_shown: MAX_SHOWN,
            suggested_before: &[],
        };
        assert!(suggestion_in(&dir, &req).is_none());
        assert!(suggestion_in(&tmp.join("none"), &req).is_none());
    }

    #[test]
    fn a_writer_in_progress_does_not_block_the_line() {
        let tmp = TempPath::new("mem-suggest-locked");
        let (root, dir) = fixture(&tmp);
        let blocker = rusqlite::Connection::open(super::super::db_path(&dir)).unwrap();
        blocker
            .execute_batch("BEGIN IMMEDIATE; DELETE FROM terms;")
            .unwrap();
        let shown = vec!["ws.rs".to_owned()];
        let req = Request {
            cwd: &root,
            shown: &shown,
            fingerprint: &[],
            also: "",
            relates: &mentions_token,
            exclusions: &Exclusions::new(&[], &root),
            max_shown: MAX_SHOWN,
            suggested_before: &[],
        };
        // WAL: quien lee no espera a quien escribe
        let started = std::time::Instant::now();
        assert!(suggestion_in(&dir, &req).is_some());
        assert!(started.elapsed() < Duration::from_millis(500));
    }
}
