//! Base de la memoria de archivos (`memory/relations.db`): proyectos, archivos, pares que se
//! usan juntos, búsquedas que terminaron en un archivo y hasta dónde se leyó cada historial.
//!
//! Guarda solo rutas relativas a la raíz del proyecto, pesos, contadores y hashes de palabras:
//! nunca texto de conversaciones ni código. Las funciones reciben un `&Connection` para poder
//! agruparse en una transacción corta (ver [`Store::write`]).
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params, params_from_iter};
use serde::Serialize;

/// Versión del esquema (`PRAGMA user_version`). Un archivo de otra versión se descarta entero:
/// sin migraciones.
const SCHEMA_VERSION: i64 = 1;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS projects(
    id INTEGER PRIMARY KEY,
    root TEXT NOT NULL UNIQUE,
    excluded INTEGER NOT NULL DEFAULT 0,
    explored_at INTEGER NOT NULL DEFAULT 0,
    last_commit TEXT
);
CREATE TABLE IF NOT EXISTS files(
    id INTEGER PRIMARY KEY,
    project INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    UNIQUE(project, path)
);
CREATE TABLE IF NOT EXISTS pairs(
    a INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE,
    b INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE,
    git REAL NOT NULL DEFAULT 0,
    used REAL NOT NULL DEFAULT 0,
    ignored REAL NOT NULL DEFAULT 0,
    seen INTEGER NOT NULL DEFAULT 0,
    shown INTEGER NOT NULL DEFAULT 0,
    last_use INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY(a, b)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS pairs_b ON pairs(b);
CREATE TABLE IF NOT EXISTS terms(
    hash INTEGER NOT NULL,
    file INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE,
    used REAL NOT NULL DEFAULT 0,
    last_use INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY(hash, file)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS terms_file ON terms(file);
CREATE TABLE IF NOT EXISTS sources(
    path TEXT PRIMARY KEY,
    offset INTEGER NOT NULL,
    head_hash INTEGER NOT NULL
);
";

/// Puntaje de un par: lo visto en Git, el uso real (pesa el doble) y las sugerencias ignoradas.
const SCORE: &str = "(p.git + 2 * p.used - p.ignored)";
/// Factor de debilitamiento de los pares no usados de un proyecto con actividad.
pub const DECAY: f64 = 0.98;
/// Un par por debajo de este puntaje ya no aporta y se borra.
pub const FLOOR: f64 = 0.05;
/// Al pasar este porcentaje del tope se poda, hasta bajar al de `PRUNE_TO`.
const PRUNE_AT: f64 = 0.90;
const PRUNE_TO: f64 = 0.75;

/// Conexión abierta a la base de relaciones.
pub struct Store {
    conn: Connection,
}

impl Store {
    /// Abre o crea la base (la usan la exploración y la integración). Un esquema de otra
    /// versión se descarta y se empieza de cero.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        if version_of(path)?.is_some_and(|v| v != SCHEMA_VERSION) {
            let _ = crate::index::remove_db(path);
        }
        let mut conn = Connection::open(path)
            .with_context(|| format!("no se pudo abrir {}", path.display()))?;
        conn.busy_timeout(Duration::from_secs(5))?;
        // antes de crear tablas: en una base nueva fija el modo; en una existente no cambia nada
        conn.pragma_update(None, "auto_vacuum", "INCREMENTAL")?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", true)?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(SCHEMA)?;
        tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        tx.commit()?;
        Ok(Self { conn })
    }

    /// Abre una base que ya existe, solo para leer en caliente, esperando como mucho `busy`.
    /// Solo lectura a propósito: una conexión que puede escribir crea y borra los archivos del
    /// WAL al abrir y cerrar, y eso costaba decenas de ms por consulta en Windows. `None` si no
    /// existe o es de otra versión.
    pub fn open_existing(path: &Path, busy: Duration) -> Option<Self> {
        if !path.is_file() {
            return None;
        }
        let conn = Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .ok()?;
        conn.busy_timeout(busy).ok()?;
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .ok()?;
        (version == SCHEMA_VERSION).then_some(Self { conn })
    }

    /// Para leer.
    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    /// Corre `f` en una transacción corta: o se guarda todo o nada.
    pub fn write<T>(&mut self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let out = f(&tx)?;
        tx.commit()?;
        Ok(out)
    }
}

/// Versión de una base existente; `None` si no existe.
fn version_of(path: &Path) -> Result<Option<i64>> {
    if !path.is_file() {
        return Ok(None);
    }
    let conn = Connection::open(path)?;
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    // 0 es una base vacía (recién creada por otro proceso): no es de otra versión
    Ok(Some(version).filter(|&v| v != 0))
}

/// Borra la base y sus archivos de WAL.
/// Más archivos que esto juntos (un turno, un período) no relaciona nada: es un barrido del
/// repo, no un tema.
pub(super) const MAX_FILES_TOGETHER: usize = 20;

// ---- proyectos y archivos ----

/// Id del proyecto `root`; lo crea si `create`.
pub fn project_id(c: &Connection, root: &str, create: bool) -> Result<Option<i64>> {
    if create {
        c.execute(
            "INSERT INTO projects(root) VALUES(?1) ON CONFLICT(root) DO NOTHING",
            [root],
        )?;
    }
    Ok(
        c.query_row("SELECT id FROM projects WHERE root = ?1", [root], |r| {
            r.get(0)
        })
        .optional()?,
    )
}

/// `true` si el proyecto está excluido por la persona.
pub fn is_excluded(c: &Connection, root: &str) -> Result<bool> {
    Ok(c.query_row(
        "SELECT excluded FROM projects WHERE root = ?1",
        [root],
        |r| r.get::<_, i64>(0),
    )
    .optional()?
    .is_some_and(|e| e != 0))
}

/// Excluye un proyecto (o lo vuelve a incluir): sus relaciones se borran y no se aprende más.
pub fn set_excluded(c: &Connection, root: &str, excluded: bool) -> Result<()> {
    let id = project_id(c, root, true)?.expect("proyecto recién creado");
    if excluded {
        c.execute("DELETE FROM files WHERE project = ?1", [id])?;
    }
    c.execute(
        "UPDATE projects SET excluded = ?2 WHERE id = ?1",
        params![id, excluded],
    )?;
    Ok(())
}

fn file_id(c: &Connection, project: i64, path: &str, create: bool) -> Result<Option<i64>> {
    if create {
        c.execute(
            "INSERT INTO files(project, path) VALUES(?1, ?2) ON CONFLICT DO NOTHING",
            params![project, path],
        )?;
    }
    Ok(c.query_row(
        "SELECT id FROM files WHERE project = ?1 AND path = ?2",
        params![project, path],
        |r| r.get(0),
    )
    .optional()?)
}

/// Ids de `paths` en un proyecto que no está excluido (los crea); vacío si está excluido.
fn file_ids(c: &Connection, root: &str, paths: &[String]) -> Result<Vec<i64>> {
    if is_excluded(c, root)? {
        return Ok(vec![]);
    }
    let project = project_id(c, root, true)?.expect("proyecto recién creado");
    let mut ids = Vec::with_capacity(paths.len());
    for p in paths {
        if let Some(id) = file_id(c, project, p, true)? {
            ids.push(id);
        }
    }
    ids.sort_unstable();
    ids.dedup();
    Ok(ids)
}

// ---- aprender ----

/// Suma un commit: cada par de sus archivos recibe `1/(n-1)` (un commit chico relaciona más
/// que uno grande).
pub fn add_commit(c: &Connection, root: &str, paths: &[String]) -> Result<()> {
    let ids = file_ids(c, root, paths)?;
    if ids.len() < 2 {
        return Ok(());
    }
    let weight = 1.0 / (ids.len() - 1) as f64;
    for_pairs(&ids, |a, b| {
        c.execute(
            "INSERT INTO pairs(a, b, git, seen) VALUES(?1, ?2, ?3, 1)
             ON CONFLICT(a, b) DO UPDATE SET git = git + ?3, seen = seen + 1",
            params![a, b, weight],
        )?;
        Ok(())
    })
}

/// Suma archivos usados juntos (un turno del agente o un período de trabajo).
pub fn add_use(c: &Connection, root: &str, paths: &[String], when: u64) -> Result<()> {
    let ids = file_ids(c, root, paths)?;
    for_pairs(&ids, |a, b| {
        c.execute(
            "INSERT INTO pairs(a, b, used, seen, last_use) VALUES(?1, ?2, 1, 1, ?3)
             ON CONFLICT(a, b) DO UPDATE SET used = used + 1, seen = seen + 1,
                 last_use = max(last_use, ?3)",
            params![a, b, when as i64],
        )?;
        Ok(())
    })
}

/// Suma que una búsqueda (huella de palabras) terminó en `path`.
pub fn add_query(
    c: &Connection,
    root: &str,
    fingerprint: &[u32],
    path: &str,
    when: u64,
) -> Result<()> {
    let Some(&id) = file_ids(c, root, &[path.to_owned()])?.first() else {
        return Ok(());
    };
    for &hash in fingerprint {
        c.execute(
            "INSERT INTO terms(hash, file, used, last_use) VALUES(?1, ?2, 1, ?3)
             ON CONFLICT(hash, file) DO UPDATE SET used = used + 1, last_use = max(last_use, ?3)",
            params![hash, id, when as i64],
        )?;
    }
    Ok(())
}

/// Anota que se sugirió `suggested` junto a `shown_with` y si el agente lo siguió.
pub fn mark_suggestion(
    c: &Connection,
    root: &str,
    shown_with: &str,
    suggested: &str,
    followed: bool,
) -> Result<()> {
    let Some(project) = project_id(c, root, false)? else {
        return Ok(());
    };
    let (Some(a), Some(b)) = (
        file_id(c, project, shown_with, false)?,
        file_id(c, project, suggested, false)?,
    ) else {
        return Ok(());
    };
    let (a, b) = (a.min(b), a.max(b));
    let ignored = if followed { 0.0 } else { 1.0 };
    c.execute(
        "UPDATE pairs SET shown = shown + 1, ignored = ignored + ?3 WHERE a = ?1 AND b = ?2",
        params![a, b, ignored],
    )?;
    Ok(())
}

/// Cada par no ordenado de `ids` (ya ordenados) una vez.
fn for_pairs(ids: &[i64], mut f: impl FnMut(i64, i64) -> Result<()>) -> Result<()> {
    for (i, &a) in ids.iter().enumerate() {
        for &b in &ids[i + 1..] {
            f(a, b)?;
        }
    }
    Ok(())
}

// ---- olvidar ----

/// Debilita los pares del proyecto que no se usaron desde `since` y borra los que quedan bajo
/// el piso. Solo se llama para proyectos con actividad: uno quieto no pierde nada.
pub fn decay(c: &Connection, root: &str, since: u64) -> Result<()> {
    let Some(project) = project_id(c, root, false)? else {
        return Ok(());
    };
    c.execute(
        "UPDATE pairs SET git = git * ?2, used = used * ?2
         WHERE last_use < ?3 AND a IN (SELECT id FROM files WHERE project = ?1)",
        params![project, DECAY, since as i64],
    )?;
    c.execute(
        &format!(
            "DELETE FROM pairs AS p WHERE {SCORE} < ?2
             AND p.a IN (SELECT id FROM files WHERE project = ?1)"
        ),
        params![project, FLOOR],
    )?;
    Ok(())
}

/// Borra los archivos del proyecto que ya no existen (con sus pares y búsquedas). Si la raíz
/// ya no existe, borra el proyecto entero. Devuelve cuántos archivos borró.
pub fn prune_missing(c: &Connection, root: &str) -> Result<usize> {
    let Some(project) = project_id(c, root, false)? else {
        return Ok(0);
    };
    let base = Path::new(root);
    if !base.is_dir() {
        let n: i64 = c.query_row(
            "SELECT count(*) FROM files WHERE project = ?1",
            [project],
            |r| r.get(0),
        )?;
        c.execute("DELETE FROM projects WHERE id = ?1", [project])?;
        return Ok(n as usize);
    }
    let mut stmt = c.prepare("SELECT id, path FROM files WHERE project = ?1")?;
    let gone: Vec<i64> = stmt
        .query_map([project], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })?
        .filter_map(std::result::Result::ok)
        .filter(|(_, path)| !base.join(path).is_file())
        .map(|(id, _)| id)
        .collect();
    for id in &gone {
        c.execute("DELETE FROM files WHERE id = ?1", [id])?;
    }
    Ok(gone.len())
}

/// Borra los proyectos que quedaron sin archivos (y que la persona no excluyó).
pub fn drop_empty_projects(c: &Connection) -> Result<usize> {
    Ok(c.execute(
        "DELETE FROM projects WHERE excluded = 0
         AND id NOT IN (SELECT DISTINCT project FROM files)",
        [],
    )?)
}

/// Borra un archivo con todas sus relaciones.
pub fn forget_file(c: &Connection, root: &str, path: &str) -> Result<bool> {
    let Some(project) = project_id(c, root, false)? else {
        return Ok(false);
    };
    Ok(c.execute(
        "DELETE FROM files WHERE project = ?1 AND path = ?2",
        params![project, path],
    )? > 0)
}

/// Borra solo la relación entre dos archivos.
pub fn forget_pair(c: &Connection, root: &str, a: &str, b: &str) -> Result<bool> {
    let Some(project) = project_id(c, root, false)? else {
        return Ok(false);
    };
    let (Some(a), Some(b)) = (
        file_id(c, project, a, false)?,
        file_id(c, project, b, false)?,
    ) else {
        return Ok(false);
    };
    Ok(c.execute(
        "DELETE FROM pairs WHERE a = ?1 AND b = ?2",
        params![a.min(b), a.max(b)],
    )? > 0)
}

/// Borra un proyecto entero.
pub fn forget_project(c: &Connection, root: &str) -> Result<bool> {
    Ok(c.execute("DELETE FROM projects WHERE root = ?1", [root])? > 0)
}

// ---- presupuesto ----

/// Tamaño de la base en bytes (páginas ocupadas por el archivo).
pub fn size_bytes(c: &Connection) -> Result<u64> {
    let pages: i64 = c.query_row("PRAGMA page_count", [], |r| r.get(0))?;
    let size: i64 = c.query_row("PRAGMA page_size", [], |r| r.get(0))?;
    Ok((pages * size) as u64)
}

/// Si la base pasa el 90 % de `budget` bytes, borra los pares de menor puntaje (y los archivos
/// que quedan sin nada) hasta bajar al 75 %, y devuelve el espacio al sistema.
pub fn enforce_budget(store: &mut Store, budget: u64) -> Result<()> {
    if (size_bytes(store.conn())? as f64) <= budget as f64 * PRUNE_AT {
        return Ok(());
    }
    // cada vuelta estima cuánto sobra; varias vueltas porque el tamaño no baja en proporción
    for _ in 0..8 {
        let size = size_bytes(store.conn())? as f64;
        let target = budget as f64 * PRUNE_TO;
        if size <= target {
            break;
        }
        store.write(|c| {
            let pairs: i64 = c.query_row("SELECT count(*) FROM pairs", [], |r| r.get(0))?;
            let drop = ((pairs as f64) * (1.0 - target / size)).ceil().max(1.0) as i64;
            c.execute(
                &format!(
                    "DELETE FROM pairs WHERE (a, b) IN
                     (SELECT a, b FROM pairs AS p ORDER BY {SCORE} ASC LIMIT ?1)"
                ),
                [drop],
            )?;
            c.execute(
                "DELETE FROM files WHERE id NOT IN (SELECT a FROM pairs)
                 AND id NOT IN (SELECT b FROM pairs) AND id NOT IN (SELECT file FROM terms)",
                [],
            )?;
            Ok(())
        })?;
        incremental_vacuum(store.conn())?;
        if store
            .conn()
            .query_row("SELECT count(*) FROM pairs", [], |r| r.get::<_, i64>(0))?
            == 0
        {
            break;
        }
    }
    Ok(())
}

/// Devuelve al sistema las páginas libres. El pragma libera una página por fila devuelta: hay
/// que recorrerlas todas.
fn incremental_vacuum(c: &Connection) -> Result<()> {
    let mut stmt = c.prepare("PRAGMA incremental_vacuum")?;
    let mut rows = stmt.query([])?;
    while rows.next()?.is_some() {}
    Ok(())
}

// ---- leer ----

/// Un archivo relacionado.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Related {
    pub path: String,
    pub score: f64,
    /// Commits y turnos en que se vieron juntos.
    pub seen: i64,
    pub git: f64,
    pub used: f64,
    pub last_use: i64,
}

/// Los vecinos de `path` en `root`, de mayor a menor puntaje.
pub fn neighbors(c: &Connection, root: &str, path: &str, limit: usize) -> Result<Vec<Related>> {
    let Some(project) = project_id(c, root, false)? else {
        return Ok(vec![]);
    };
    let Some(id) = file_id(c, project, path, false)? else {
        return Ok(vec![]);
    };
    neighbors_of(c, id, limit)
}

/// Como [`neighbors`], con el id del archivo ya resuelto.
fn neighbors_of(c: &Connection, id: i64, limit: usize) -> Result<Vec<Related>> {
    let mut stmt = c.prepare_cached(&format!(
        "SELECT f.path, {SCORE}, p.seen, p.git, p.used, p.last_use FROM pairs AS p
         JOIN files AS f ON f.id = CASE WHEN p.a = ?1 THEN p.b ELSE p.a END
         WHERE p.a = ?1 OR p.b = ?1
         ORDER BY {SCORE} DESC LIMIT ?2"
    ))?;
    let rows = stmt.query_map(params![id, limit as i64], |r| {
        Ok(Related {
            path: r.get(0)?,
            score: r.get(1)?,
            seen: r.get(2)?,
            git: r.get(3)?,
            used: r.get(4)?,
            last_use: r.get(5)?,
        })
    })?;
    Ok(rows.filter_map(std::result::Result::ok).collect())
}

/// Archivos en los que terminaron búsquedas parecidas a `fingerprint` (que comparten al menos
/// la mitad de sus palabras, como `stats::similar`), de más a menos usados.
pub fn by_query(
    c: &Connection,
    root: &str,
    fingerprint: &[u32],
    limit: usize,
) -> Result<Vec<(String, f64)>> {
    let Some(project) = project_id(c, root, false)? else {
        return Ok(vec![]);
    };
    if fingerprint.is_empty() {
        return Ok(vec![]);
    }
    let marks = vec!["?"; fingerprint.len()].join(",");
    let sql = format!(
        "SELECT f.path, sum(t.used), count(*) FROM terms AS t JOIN files AS f ON f.id = t.file
         WHERE f.project = {project} AND t.hash IN ({marks})
         GROUP BY t.file HAVING count(*) * 2 >= {n}
         ORDER BY sum(t.used) DESC LIMIT {limit}",
        n = fingerprint.len()
    );
    let mut stmt = c.prepare(&sql)?;
    let rows = stmt.query_map(params_from_iter(fingerprint.iter()), |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?))
    })?;
    Ok(rows.filter_map(std::result::Result::ok).collect())
}

/// Un proyecto, para el Manager.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProjectInfo {
    pub root: String,
    pub files: i64,
    pub pairs: i64,
    pub excluded: bool,
    pub explored_at: i64,
}

/// Todos los proyectos con sus cantidades.
pub fn projects(c: &Connection) -> Result<Vec<ProjectInfo>> {
    let mut stmt = c.prepare(
        "SELECT p.root, p.excluded, p.explored_at,
            (SELECT count(*) FROM files WHERE project = p.id),
            (SELECT count(*) FROM pairs WHERE a IN (SELECT id FROM files WHERE project = p.id))
         FROM projects AS p ORDER BY p.root",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(ProjectInfo {
            root: r.get(0)?,
            excluded: r.get::<_, i64>(1)? != 0,
            explored_at: r.get(2)?,
            files: r.get(3)?,
            pairs: r.get(4)?,
        })
    })?;
    Ok(rows.filter_map(std::result::Result::ok).collect())
}

/// Un archivo con sus relaciones, para la vista Controlar.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FileEntry {
    pub path: String,
    pub relations: Vec<Related>,
}

/// Una página del listado de archivos de un proyecto.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Listing {
    pub total: i64,
    pub files: Vec<FileEntry>,
}

/// Relaciones que se muestran por archivo en el listado.
const LIST_RELATIONS: usize = 20;

/// Archivos de `root` cuya ruta contiene `filter` (sin distinguir mayúsculas), los más
/// relacionados primero, con sus relaciones.
pub fn list(
    c: &Connection,
    root: &str,
    filter: &str,
    offset: usize,
    limit: usize,
) -> Result<Listing> {
    let Some(project) = project_id(c, root, false)? else {
        return Ok(Listing {
            total: 0,
            files: vec![],
        });
    };
    let like = format!("%{}%", filter.replace(['%', '_'], ""));
    let total: i64 = c.query_row(
        "SELECT count(*) FROM files WHERE project = ?1 AND path LIKE ?2",
        params![project, like],
        |r| r.get(0),
    )?;
    let mut stmt = c.prepare(&format!(
        "SELECT f.id, f.path FROM files AS f WHERE f.project = ?1 AND f.path LIKE ?2
         ORDER BY (SELECT coalesce(sum({SCORE}), 0) FROM pairs AS p WHERE p.a = f.id OR p.b = f.id)
         DESC, f.path LIMIT ?3 OFFSET ?4"
    ))?;
    let rows: Vec<(i64, String)> = stmt
        .query_map(params![project, like, limit as i64, offset as i64], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?
        .filter_map(std::result::Result::ok)
        .collect();
    let mut files = Vec::with_capacity(rows.len());
    for (id, path) in rows {
        let relations = neighbors_of(c, id, LIST_RELATIONS)?;
        files.push(FileEntry { path, relations });
    }
    Ok(Listing { total, files })
}

// ---- lo ya leído ----

/// Hasta dónde se leyó un historial y el hash de su comienzo (detecta un archivo reemplazado).
pub fn source(c: &Connection, path: &str) -> Result<Option<(u64, u64)>> {
    Ok(c.query_row(
        "SELECT offset, head_hash FROM sources WHERE path = ?1",
        [path],
        |r| Ok((r.get::<_, i64>(0)? as u64, r.get::<_, i64>(1)? as u64)),
    )
    .optional()?)
}

pub fn set_source(c: &Connection, path: &str, offset: u64, head_hash: u64) -> Result<()> {
    c.execute(
        "INSERT INTO sources(path, offset, head_hash) VALUES(?1, ?2, ?3)
         ON CONFLICT(path) DO UPDATE SET offset = ?2, head_hash = ?3",
        params![path, offset as i64, head_hash as i64],
    )?;
    Ok(())
}

/// Último commit procesado del proyecto.
pub fn last_commit(c: &Connection, root: &str) -> Result<Option<String>> {
    Ok(c.query_row(
        "SELECT last_commit FROM projects WHERE root = ?1",
        [root],
        |r| r.get::<_, Option<String>>(0),
    )
    .optional()?
    .flatten())
}

pub fn set_last_commit(c: &Connection, root: &str, commit: &str) -> Result<()> {
    project_id(c, root, true)?;
    c.execute(
        "UPDATE projects SET last_commit = ?2 WHERE root = ?1",
        params![root, commit],
    )?;
    Ok(())
}

/// Marca la fecha de exploración de un proyecto que ya existe (no crea proyectos vacíos).
pub fn set_explored(c: &Connection, root: &str, when: u64) -> Result<()> {
    c.execute(
        "UPDATE projects SET explored_at = ?2 WHERE root = ?1",
        params![root, when as i64],
    )?;
    Ok(())
}

/// Raíces de todos los proyectos guardados.
pub fn roots(c: &Connection) -> Result<Vec<String>> {
    let mut stmt = c.prepare("SELECT root FROM projects ORDER BY root")?;
    let rows = stmt.query_map([], |r| r.get(0))?;
    Ok(rows.filter_map(std::result::Result::ok).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::TempPath;

    fn store(dir: &Path) -> Store {
        Store::open(&dir.join("relations.db")).unwrap()
    }

    fn files(dir: &Path, names: &[&str]) -> Vec<String> {
        for n in names {
            let p = dir.join(n);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "x").unwrap();
        }
        names.iter().map(|n| (*n).to_owned()).collect()
    }

    #[test]
    fn neighbors_come_by_score_and_use_weighs_more_than_git() {
        let tmp = TempPath::new("mem-neighbors");
        let root = tmp.join("repo");
        let r = root.to_string_lossy().to_string();
        let names = files(&root, &["a.rs", "b.rs", "c.rs"]);
        let mut s = store(&tmp);
        s.write(|c| {
            add_commit(c, &r, &names[..2])?; // a-b: git 1
            add_use(c, &r, &[names[0].clone(), names[2].clone()], 10) // a-c: used 1
        })
        .unwrap();
        let n = neighbors(s.conn(), &r, "a.rs", 5).unwrap();
        assert_eq!(n[0].path, "c.rs");
        assert_eq!(n[1].path, "b.rs");
        assert!(neighbors(s.conn(), &r, "zz.rs", 5).unwrap().is_empty());
    }

    #[test]
    fn a_big_commit_relates_less_than_a_small_one() {
        let tmp = TempPath::new("mem-commit");
        let root = tmp.join("repo");
        let r = root.to_string_lossy().to_string();
        let names = files(&root, &["a", "b", "c", "d", "e"]);
        let mut s = store(&tmp);
        s.write(|c| add_commit(c, &r, &names)).unwrap();
        let n = neighbors(s.conn(), &r, "a", 5).unwrap();
        assert!((n[0].git - 0.25).abs() < 1e-9);
    }

    #[test]
    fn similar_queries_find_the_file_they_ended_in() {
        let tmp = TempPath::new("mem-query");
        let root = tmp.join("repo");
        let r = root.to_string_lossy().to_string();
        files(&root, &["auth.rs"]);
        let mut s = store(&tmp);
        s.write(|c| add_query(c, &r, &[1, 2, 3, 4], "auth.rs", 5))
            .unwrap();
        assert_eq!(
            by_query(s.conn(), &r, &[1, 2, 9], 3).unwrap()[0].0,
            "auth.rs"
        );
        assert!(by_query(s.conn(), &r, &[1, 8, 9], 3).unwrap().is_empty());
    }

    #[test]
    fn decay_only_touches_projects_with_activity_and_drops_weak_pairs() {
        let tmp = TempPath::new("mem-decay");
        let (one, two) = (tmp.join("one"), tmp.join("two"));
        let (r1, r2) = (
            one.to_string_lossy().to_string(),
            two.to_string_lossy().to_string(),
        );
        let n1 = files(&one, &["a", "b"]);
        let n2 = files(&two, &["a", "b"]);
        let mut s = store(&tmp);
        s.write(|c| {
            add_commit(c, &r1, &n1)?;
            add_commit(c, &r2, &n2)
        })
        .unwrap();
        for _ in 0..200 {
            s.write(|c| decay(c, &r1, 100)).unwrap();
        }
        assert!(neighbors(s.conn(), &r1, "a", 5).unwrap().is_empty());
        assert_eq!(neighbors(s.conn(), &r2, "a", 5).unwrap()[0].git, 1.0);
    }

    #[test]
    fn missing_files_and_roots_are_pruned_with_their_relations() {
        let tmp = TempPath::new("mem-prune");
        let root = tmp.join("repo");
        let r = root.to_string_lossy().to_string();
        let names = files(&root, &["a", "b", "c"]);
        let mut s = store(&tmp);
        s.write(|c| add_commit(c, &r, &names)).unwrap();
        std::fs::remove_file(root.join("b")).unwrap();
        assert_eq!(s.write(|c| prune_missing(c, &r)).unwrap(), 1);
        let n = neighbors(s.conn(), &r, "a", 5).unwrap();
        assert_eq!(n.len(), 1);
        assert_eq!(n[0].path, "c");
        std::fs::remove_dir_all(&root).unwrap();
        s.write(|c| prune_missing(c, &r)).unwrap();
        assert!(projects(s.conn()).unwrap().is_empty());
    }

    #[test]
    fn forget_a_file_a_pair_and_a_project() {
        let tmp = TempPath::new("mem-forget");
        let root = tmp.join("repo");
        let r = root.to_string_lossy().to_string();
        let names = files(&root, &["a", "b", "c"]);
        let mut s = store(&tmp);
        s.write(|c| add_commit(c, &r, &names)).unwrap();
        assert!(s.write(|c| forget_pair(c, &r, "b", "a")).unwrap());
        assert_eq!(neighbors(s.conn(), &r, "a", 5).unwrap().len(), 1);
        assert!(s.write(|c| forget_file(c, &r, "c")).unwrap());
        assert!(neighbors(s.conn(), &r, "a", 5).unwrap().is_empty());
        assert!(s.write(|c| forget_project(c, &r)).unwrap());
        assert!(projects(s.conn()).unwrap().is_empty());
    }

    #[test]
    fn excluded_projects_learn_nothing() {
        let tmp = TempPath::new("mem-excluded");
        let root = tmp.join("repo");
        let r = root.to_string_lossy().to_string();
        let names = files(&root, &["a", "b"]);
        let mut s = store(&tmp);
        s.write(|c| {
            set_excluded(c, &r, true)?;
            add_commit(c, &r, &names)
        })
        .unwrap();
        assert!(neighbors(s.conn(), &r, "a", 5).unwrap().is_empty());
        assert!(projects(s.conn()).unwrap()[0].excluded);
    }

    #[test]
    fn the_listing_filters_and_pages() {
        let tmp = TempPath::new("mem-list");
        let root = tmp.join("repo");
        let r = root.to_string_lossy().to_string();
        let names = files(&root, &["src/auth.rs", "src/ws.rs", "docs/auth.md"]);
        let mut s = store(&tmp);
        s.write(|c| add_commit(c, &r, &names)).unwrap();
        let all = list(s.conn(), &r, "", 0, 10).unwrap();
        assert_eq!(all.total, 3);
        assert_eq!(all.files[0].relations.len(), 2);
        let auth = list(s.conn(), &r, "AUTH", 0, 10).unwrap();
        assert_eq!(auth.total, 2);
        assert_eq!(list(s.conn(), &r, "auth", 1, 1).unwrap().files.len(), 1);
    }

    #[test]
    fn over_budget_the_weakest_pairs_go_first() {
        let tmp = TempPath::new("mem-budget");
        let root = tmp.join("repo");
        let r = root.to_string_lossy().to_string();
        let names: Vec<String> = (0..60).map(|i| format!("f{i}")).collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        files(&root, &refs);
        let mut s = store(&tmp);
        s.write(|c| {
            add_commit(c, &r, &names)?; // muchos pares débiles
            add_use(c, &r, &names[..2], 1) // uno fuerte
        })
        .unwrap();
        let size = size_bytes(s.conn()).unwrap();
        enforce_budget(&mut s, size / 2).unwrap();
        assert!(size_bytes(s.conn()).unwrap() as f64 <= (size / 2) as f64 * PRUNE_TO + 4096.0);
        assert_eq!(neighbors(s.conn(), &r, "f0", 1).unwrap()[0].path, "f1");
    }

    #[test]
    fn an_old_schema_is_discarded() {
        let tmp = TempPath::new("mem-schema");
        std::fs::create_dir_all(&*tmp).unwrap();
        let path = tmp.join("relations.db");
        {
            let c = Connection::open(&path).unwrap();
            c.execute_batch("CREATE TABLE old(x); PRAGMA user_version = 99;")
                .unwrap();
        }
        let s = Store::open(&path).unwrap();
        let old: i64 = s
            .conn()
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE name = 'old'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(old, 0);
        assert!(Store::open_existing(&path, Duration::from_millis(20)).is_some());
        assert!(Store::open_existing(&tmp.join("none.db"), Duration::from_millis(20)).is_none());
    }
}
