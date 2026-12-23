//! Índice SQLite incremental en `.unicorn/index.db`.
//!
//! Es una caché del procesamiento por archivo, no otro motor de búsqueda: guarda
//! el texto, sus tokens por línea, los fragmentos estructurales de tree-sitter
//! y el estado de cada archivo.
//! La fragmentación, la puntuación, el grafo y la segunda pasada siguen siendo el
//! mismo código de la búsqueda directa. Los fragmentos dependen de la consulta
//! (ventanas alrededor de las coincidencias): los rangos y campos finales se
//! componen con los datos guardados. FTS5 (trigram) preselecciona los archivos
//! que pueden contener un término.
mod read;
mod schema;
mod status;
mod write;

use std::path::{Path, PathBuf};

pub use read::{FileState, Index};
pub use schema::SCHEMA_VERSION;
pub(crate) use schema::remove_db;
pub use status::{IndexStatus, index_status, render_status};
pub(crate) use write::write_gitignore;
pub use write::{UpdateReport, render_update, update};

use crate::model::Query;
use crate::walk::{normalize, to_slash};

/// Directorio del índice dentro del proyecto.
pub const DIR_NAME: &str = ".unicorn";
/// Nombre de la base dentro del directorio del índice.
pub const DB_FILE: &str = "index.db";

/// Qué se guardó de un archivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    /// Texto legible: contenido y esquema guardados.
    Text = 0,
    /// Supera `content::MAX_FILE_BYTES`: no se lee.
    Large = 1,
    /// Contiene bytes nulos al principio.
    Binary = 2,
    /// No se pudo leer.
    Unreadable = 3,
}

impl FileKind {
    fn from_i64(v: i64) -> Self {
        match v {
            0 => FileKind::Text,
            1 => FileKind::Large,
            2 => FileKind::Binary,
            _ => FileKind::Unreadable,
        }
    }
}

/// Ruta de la base de datos para un directorio de índice.
pub fn db_path(dir: &Path) -> PathBuf {
    dir.join(DB_FILE)
}

/// Ruta absoluta y normalizada léxicamente (sin `.`/`..`, sin resolver enlaces).
pub fn absolute(p: &Path) -> PathBuf {
    normalize(&std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf()))
}

/// Ruta de `abs` relativa a `root` con `/` (la clave del archivo en el índice).
fn key_of(root: &Path, abs: &Path) -> Option<String> {
    let rel = absolute(abs);
    let rel = rel.strip_prefix(root).ok()?;
    Some(to_slash(rel))
}

/// Dónde está la base de datos que usa una búsqueda: el directorio indicado en
/// la consulta o el primer `.unicorn/index.db` que haya subiendo desde la ruta
/// buscada. `None` si el índice está desactivado o no existe.
pub fn locate(q: &Query) -> Option<PathBuf> {
    if !q.use_index {
        return None;
    }
    if let Some(dir) = &q.index_dir {
        let db = db_path(dir);
        return db.is_file().then_some(db);
    }
    find_from(q.paths.first()?)
}

/// Directorio de estado (memoria de búsqueda y caché semántica): junto al índice si
/// existe; si no, la carpeta temporal del usuario, para no crear `.unicorn/` en el
/// proyecto ni en cada subcarpeta buscada. Garantiza `.gitignore`.
pub fn state_dir(q: &Query) -> anyhow::Result<PathBuf> {
    let dir = match (&q.index_dir, locate(q)) {
        (Some(dir), _) => dir.clone(),
        (None, Some(db)) => db.parent().map(Path::to_path_buf).unwrap_or_default(),
        (None, None) => temp_state_dir(),
    };
    write_gitignore(&dir)?;
    Ok(dir)
}

/// Variable (oculta, para pruebas) que redirige la carpeta de usuario de Unicorn:
/// su estado temporal y su `unicorn.toml`.
pub const HOME_ENV: &str = "UNICORN_HOME";

/// Carpeta de usuario de Unicorn si se redirigió con [`HOME_ENV`]. Los tests unitarios la tienen
/// siempre redirigida: ninguno lee ni escribe la carpeta real del usuario.
pub fn home_override() -> Option<PathBuf> {
    let set = std::env::var_os(HOME_ENV)
        .filter(|h| !h.is_empty())
        .map(PathBuf::from);
    #[cfg(test)]
    let set = set.or_else(|| Some(std::env::temp_dir().join("unicorn-test-home")));
    set
}

/// Carpeta de usuario: la de [`HOME_ENV`] o `~/.unicorn`.
pub fn user_dir() -> Option<PathBuf> {
    home_override().or_else(|| os_home().map(|h| h.join(DIR_NAME)))
}

/// Carpeta personal del sistema (`USERPROFILE` o `HOME`), donde están los historiales de los
/// agentes.
pub fn os_home() -> Option<PathBuf> {
    let var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(var)
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
}

/// `<carpeta de usuario>/tmp` (junto a los modelos descargados); sin carpeta de usuario,
/// la temporal del sistema.
pub fn temp_state_dir() -> PathBuf {
    user_dir().map_or_else(
        || std::env::temp_dir().join("unicorn"),
        |dir| dir.join("tmp"),
    )
}

/// Primer `.unicorn/index.db` desde `start` (un archivo cuenta por su carpeta) hacia arriba.
pub fn find_from(start: &Path) -> Option<PathBuf> {
    let start = absolute(start);
    let start = if start.is_file() {
        start.parent()?.to_path_buf()
    } else {
        start
    };
    let install_home = crate::neural::installation_home();
    start
        .ancestors()
        .filter(|dir| Some(*dir) != install_home.as_deref())
        .map(|dir| db_path(&dir.join(DIR_NAME)))
        .find(|db| db.is_file())
}
