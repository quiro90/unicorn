//! Memoria de archivos: qué archivos se usan juntos y en qué archivo terminan las búsquedas,
//! aprendido de Git, de los historiales de los agentes y del uso real.
//!
//! Siempre activa y sin texto de conversaciones: rutas relativas, pesos y huellas de palabras.
//! La memoria de sesiones (`sessions/`), opcional, sí guarda notas destiladas por un LLM local.
//! Lo pesado (leer historiales y Git) lo hace la exploración (`unicorn memory explore`), un
//! proceso aparte que se lanza desde el Manager. En caliente, Unicorn solo agrega eventos a un
//! registro y lee la base con una espera corta: la memoria nunca frena ni rompe una respuesta.
pub mod eval;
mod events;
pub mod explore;
mod git;
mod history;
pub mod recent;
pub mod sessions;
pub mod store;
mod suggest;

use std::path::{Path, PathBuf};

pub use suggest::{Request as SuggestRequest, suggestion};

/// Carpeta de la memoria dentro de la de usuario.
const DIR: &str = "memory";
const DB: &str = "relations.db";
const EVENTS: &str = "events.jsonl";

/// `<carpeta de usuario>/memory`; `None` sin carpeta de usuario.
pub fn dir() -> Option<PathBuf> {
    crate::index::user_dir().map(|d| d.join(DIR))
}

pub fn db_path(dir: &Path) -> PathBuf {
    dir.join(DB)
}

fn events_path(dir: &Path) -> PathBuf {
    dir.join(EVENTS)
}

/// Vaciar la memoria: la base y los eventos pendientes, también los que una integración en
/// curso ya renombró (`events.<n>.jsonl`). La memoria sigue activa y vuelve a aprender.
pub fn forget_all(dir: &Path) {
    let _ = crate::index::remove_db(&db_path(dir));
    let (stem, ext) = EVENTS.split_at(EVENTS.find('.').unwrap_or(EVENTS.len()));
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with(stem) && name.ends_with(ext) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// `path` relativa a `root`, con `/`; `None` si está afuera.
pub(crate) fn relative(root: &Path, path: &Path) -> Option<String> {
    let rel = path.strip_prefix(root).ok()?;
    let text = rel.to_string_lossy().replace('\\', "/");
    (!text.is_empty()).then_some(text)
}

/// Rutas tal como las mostró Unicorn (relativas a `cwd`) pasadas a relativas a `root`.
fn to_root(root: &Path, cwd: &Path, paths: &[String]) -> Vec<String> {
    paths
        .iter()
        .filter_map(|p| relative(root, &crate::index::absolute(&cwd.join(p))))
        .collect()
}

/// Anota lo que hizo una consulta: lo que mostró una búsqueda (con su huella y lo sugerido) o
/// los archivos que se leyeron. Se llama después de responder.
pub fn record(sample: &crate::stats::Sample, cwd: &Path) {
    let Some(dir) = dir() else {
        return;
    };
    let root = &sample.root;
    let key = crate::stats::key(root);
    let now = crate::walk::unix_now();
    if !sample.opened.is_empty() {
        events::append(
            &events_path(&dir),
            &events::Event {
                t: now,
                root: key.clone(),
                kind: events::Kind::Open,
                fp: vec![],
                files: to_root(root, cwd, &sample.opened),
                suggested: vec![],
            },
        );
    }
    if !sample.shown.is_empty() {
        events::append(
            &events_path(&dir),
            &events::Event {
                t: now,
                root: key,
                kind: events::Kind::Search,
                fp: sample.fingerprint.clone(),
                files: to_root(root, cwd, &sample.shown),
                suggested: to_root(root, cwd, &sample.suggested),
            },
        );
    }
}

/// Anota que el agente leyó o editó `path` con sus propias herramientas (lo llama el hook).
pub fn record_tool(cwd: &Path, path: &Path, edit: bool) {
    let Some(dir) = dir() else {
        return;
    };
    let root = crate::stats::project_root(cwd);
    let absolute = crate::index::absolute(&cwd.join(path));
    let Some(file) = relative(&root, &absolute) else {
        return;
    };
    events::append(
        &events_path(&dir),
        &events::Event {
            t: crate::walk::unix_now(),
            root: crate::stats::key(&root),
            kind: if edit {
                events::Kind::Edit
            } else {
                events::Kind::Open
            },
            fp: vec![],
            files: vec![file],
            suggested: vec![],
        },
    );
}

/// Integra los eventos pendientes y aplica el tope (lo llama el daemon al quedar inactivo).
/// No hace nada si hay una exploración en curso: ella integra al empezar.
pub fn integrate_pending(budget_mb: u64) -> anyhow::Result<()> {
    let Some(dir) = dir() else {
        return Ok(());
    };
    let events = events_path(&dir);
    if !events.is_file() || explore::running(&dir).is_some() {
        return Ok(());
    }
    let mut store = store::Store::open(&db_path(&dir))?;
    events::integrate(&mut store, &events)?;
    store::enforce_budget(&mut store, budget_mb * 1024 * 1024)
}
