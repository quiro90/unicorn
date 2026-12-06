//! Esquema SQLite del índice, su versión y la apertura de la base.
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OpenFlags, params};

/// Versión del esquema; si no coincide, el índice se reconstruye entero.
pub const SCHEMA_VERSION: u32 = 7;

/// Tope de memoria mapeada para leer el índice (1 GiB; solo se mapea lo que ocupa el archivo).
const MMAP_BYTES: i64 = 1 << 30;

/// Espera máxima (ms) si otro proceso está escribiendo el índice.
const BUSY_TIMEOUT_MS: u64 = 5_000;

const SCHEMA: &str = "
CREATE TABLE meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
) WITHOUT ROWID;

-- un archivo del proyecto; `kind`: ver `FileKind`
CREATE TABLE files (
    id          INTEGER PRIMARY KEY,
    path        TEXT NOT NULL UNIQUE,
    size        INTEGER NOT NULL,
    mtime       INTEGER NOT NULL,
    hash        INTEGER NOT NULL,
    kind        INTEGER NOT NULL,
    ext         TEXT NOT NULL,
    has_outline INTEGER NOT NULL,
    content     TEXT,
    line_tokens TEXT
);

-- esquema estructural de tree-sitter: definiciones y cabeceras
CREATE TABLE chunks (
    file_id      INTEGER NOT NULL,
    ord          INTEGER NOT NULL,
    start_row    INTEGER NOT NULL,
    end_row      INTEGER NOT NULL,
    decl_row     INTEGER NOT NULL,
    name         TEXT NOT NULL,
    symbol       TEXT NOT NULL,
    kind         TEXT NOT NULL,
    signature    TEXT NOT NULL,
    is_test      INTEGER NOT NULL,
    has_children INTEGER NOT NULL,
    PRIMARY KEY (file_id, ord)
) WITHOUT ROWID;

CREATE TABLE headers (
    file_id   INTEGER NOT NULL,
    ord       INTEGER NOT NULL,
    start_row INTEGER NOT NULL,
    end_row   INTEGER NOT NULL,
    PRIMARY KEY (file_id, ord)
) WITHOUT ROWID;

-- preselección por subcadena (trigram, sin distinguir mayúsculas) sobre el texto;
-- sin duplicar el texto guardado en files
CREATE VIRTUAL TABLE fts USING fts5(
    content,
    content = '',
    contentless_delete = 1,
    tokenize = 'trigram'
);

-- claves de las raíces Snowball en inglés y español (una fila por archivo)
CREATE VIRTUAL TABLE fts_stems USING fts5(
    stems,
    content = '',
    contentless_delete = 1,
    detail = none
);
";

/// Qué hay en el disco al abrir la base para actualizarla.
pub struct Opened {
    pub conn: Connection,
    /// Se descartó un índice previo (versión de esquema o raíz distintas).
    pub rebuilt: bool,
}

fn busy(conn: &Connection) -> Result<()> {
    conn.busy_timeout(std::time::Duration::from_millis(BUSY_TIMEOUT_MS))?;
    Ok(())
}

pub fn meta_get(conn: &Connection, key: &str) -> Result<Option<String>> {
    let mut stmt = conn.prepare_cached("SELECT value FROM meta WHERE key = ?1")?;
    let mut rows = stmt.query(params![key])?;
    Ok(rows.next()?.map(|r| r.get(0)).transpose()?)
}

pub fn meta_set(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.prepare_cached("INSERT OR REPLACE INTO meta(key, value) VALUES (?1, ?2)")?
        .execute(params![key, value])?;
    Ok(())
}

/// Versión de esquema y raíz guardadas, si la base tiene metadatos.
fn stored_identity(conn: &Connection) -> Option<(u32, String)> {
    let version = meta_get(conn, "schema_version").ok()??.parse().ok()?;
    Some((version, meta_get(conn, "root").ok()??))
}

/// Abre solo lectura y devuelve la raíz del proyecto indexado. Falla si no hay
/// base legible o si su esquema es de otra versión.
pub fn open_read_only(db: &Path) -> Result<(Connection, String)> {
    let conn = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .with_context(|| format!("no se pudo abrir {}", db.display()))?;
    // lecturas por memoria mapeada: sin una llamada al sistema por página
    conn.pragma_update(None, "mmap_size", MMAP_BYTES)?;
    let (version, root) = stored_identity(&conn).context("el índice no tiene metadatos válidos")?;
    if version != SCHEMA_VERSION {
        bail!(
            "el índice usa el esquema {version} y esta versión espera el {SCHEMA_VERSION}; ejecuta `unicorn admin index`"
        );
    }
    Ok((conn, root))
}

/// Abre (o crea) la base para actualizarla. Reconstruye si la versión del
/// esquema o la raíz del proyecto no coinciden.
pub fn open_for_update(db: &Path, root: &str) -> Result<Opened> {
    if let Some(dir) = db.parent() {
        fs::create_dir_all(dir).with_context(|| format!("no se pudo crear {}", dir.display()))?;
    }
    let mut rebuilt = false;
    if db.exists() {
        let current = Connection::open(db)
            .ok()
            .and_then(|c| stored_identity(&c))
            .is_some_and(|(version, stored_root)| version == SCHEMA_VERSION && stored_root == root);
        if !current {
            remove_db(db)?;
            rebuilt = true;
        }
    }
    let fresh = !db.exists();
    let conn =
        Connection::open(db).with_context(|| format!("no se pudo abrir {}", db.display()))?;
    busy(&conn)?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    if fresh {
        conn.execute_batch(SCHEMA)?;
        meta_set(&conn, "schema_version", &SCHEMA_VERSION.to_string())?;
        meta_set(&conn, "root", root)?;
    }
    Ok(Opened { conn, rebuilt })
}

/// Borra la base y sus archivos auxiliares.
pub(crate) fn remove_db(db: &Path) -> Result<()> {
    for suffix in ["", "-journal", "-wal", "-shm"] {
        let mut name = db.as_os_str().to_owned();
        name.push(suffix);
        let path = Path::new(&name);
        if path.exists() {
            fs::remove_file(path)
                .with_context(|| format!("no se pudo borrar {}", path.display()))?;
        }
    }
    Ok(())
}
