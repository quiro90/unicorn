//! La conexión SQLite de la memoria de archivos (`relations.db`): cómo se abre, cómo se versiona
//! y cómo se escribe. El esquema y las consultas están en [`super::store`].
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result};
use rusqlite::{Connection, OpenFlags, TransactionBehavior};

use super::store::{SCHEMA, VERSION};

/// Conexión abierta a la base de relaciones (la usan la exploración y la integración para
/// escribir, y la búsqueda en caliente para leer). Un archivo de otra versión
/// (`PRAGMA user_version`) se descarta entero: sin migraciones.
pub struct Store {
    conn: Connection,
}

impl Store {
    /// Abre o crea la base. Un esquema de otra versión se descarta y se empieza de cero.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        if version_of(path)?.is_some_and(|v| v != VERSION) {
            let _ = crate::index::remove_db(path);
        }
        let mut conn =
            Connection::open(path).with_context(|| format!("cannot open {}", path.display()))?;
        conn.busy_timeout(Duration::from_secs(5))?;
        // antes de crear tablas: en una base nueva fija el modo; en una existente no cambia nada
        conn.pragma_update(None, "auto_vacuum", "INCREMENTAL")?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", true)?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(SCHEMA)?;
        tx.execute_batch(super::batch::SCHEMA)?;
        tx.pragma_update(None, "user_version", VERSION)?;
        tx.commit()?;
        Ok(Self { conn })
    }

    /// Abre una base que ya existe, solo para leer en caliente, esperando como mucho `busy`.
    /// `None` si no se puede usar, por lo que sea (no existe, está vacía, es de otra versión o no
    /// se puede leer): la memoria nunca traba a quien la consulta.
    /// Solo lectura a propósito: una conexión que puede escribir crea y borra los archivos del
    /// WAL al abrir y cerrar, y eso costaba decenas de ms por consulta en Windows.
    pub fn open_existing(path: &Path, busy: Duration) -> Option<Self> {
        if !path.is_file() {
            return None;
        }
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .ok()?;
        conn.busy_timeout(busy).ok()?;
        let found: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .ok()?;
        (found == VERSION).then_some(Self { conn })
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

/// Versión de una base existente; `None` si no existe o está vacía.
fn version_of(path: &Path) -> Result<Option<i64>> {
    if !path.is_file() {
        return Ok(None);
    }
    let conn = Connection::open(path)?;
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    // 0 es una base vacía (recién creada por otro proceso): no es de otra versión
    Ok(Some(version).filter(|&v| v != 0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::TempPath;

    #[test]
    fn a_base_of_another_version_is_not_read_and_is_replaced_on_open() {
        let tmp = TempPath::new("memory-db");
        let path = tmp.join("x.db");
        let busy = Duration::from_millis(50);
        std::fs::create_dir_all(&*tmp).unwrap();
        let old = Connection::open(&path).unwrap();
        old.execute_batch("CREATE TABLE t(x INTEGER); PRAGMA user_version = 99;")
            .unwrap();
        drop(old);
        assert!(Store::open_existing(&path, busy).is_none());
        let (empty, broken) = (tmp.join("vacia.db"), tmp.join("rota.db"));
        std::fs::write(&empty, "").unwrap();
        std::fs::write(&broken, "esto no es SQLite ".repeat(100)).unwrap();
        for other in [&tmp.join("falta.db"), &empty, &broken] {
            assert!(Store::open_existing(other, busy).is_none());
        }
        let new = Store::open(&path).unwrap();
        let old_table: i64 = new
            .conn()
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE name = 't'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(old_table, 0, "la base vieja se descartó entera");
        drop(new);
        assert!(Store::open_existing(&path, busy).is_some());
    }
}
