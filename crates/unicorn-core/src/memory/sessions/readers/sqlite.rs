//! Lo común de los clientes que guardan sus sesiones en SQLite.
use std::io::{Error, Result};
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags, Row};

use crate::memory::history::{Agent, DbSession, Source};

/// La base de un cliente en solo lectura: Unicorn nunca escribe en ella.
pub fn open(db: &Path) -> Result<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(db, flags).map_err(Error::other)?;
    conn.busy_timeout(Duration::from_secs(2))
        .map_err(Error::other)?;
    Ok(conn)
}

/// Las sesiones de `db` con una sola consulta, que devuelve ID, tamaño, fecha (segundos) y carpeta
/// (puede ser nula); `keep` decide por la carpeta. Una base ausente, ocupada o con otro esquema no
/// aporta nada y se reintenta en la próxima corrida.
pub fn sessions(
    agent: Agent,
    db: &Path,
    sql: &str,
    keep: &dyn Fn(Option<&Path>) -> bool,
) -> Vec<Source> {
    if !db.is_file() {
        return vec![];
    }
    let list = |conn: Connection| -> rusqlite::Result<Vec<Source>> {
        let mut stmt = conn.prepare(sql)?;
        let mut rows = stmt.query([])?;
        let mut found = Vec::new();
        while let Some(row) = rows.next()? {
            let cwd: Option<String> = row.get(3)?;
            if keep(cwd.as_deref().map(Path::new)) {
                found.push(Source::session(agent, session(db, row)?));
            }
        }
        Ok(found)
    };
    let found = open(db).and_then(|conn| list(conn).map_err(Error::other));
    found.unwrap_or_else(|error| {
        crate::dev_log!(
            sessions,
            unreadable {
                agent: agent.name(),
                path: db.to_string_lossy(),
                error: error.to_string(),
            }
        );
        vec![]
    })
}

fn session(db: &Path, row: &Row) -> rusqlite::Result<DbSession> {
    let count = |column| -> rusqlite::Result<u64> {
        Ok(row.get::<_, Option<i64>>(column)?.unwrap_or(0).max(0) as u64)
    };
    Ok(DbSession {
        db: PathBuf::from(db),
        id: row.get(0)?,
        size: count(1)?,
        modified: count(2)?,
    })
}
