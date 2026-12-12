//! La conexión SQLite de las dos memorias: la de archivos (`relations.db`) y la de sesiones
//! (`sessions.db`). Son bases separadas con esquemas propios; lo que comparten es cómo se abren,
//! cómo se versionan y cómo se escribe en ellas.
use std::marker::PhantomData;
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OpenFlags, TransactionBehavior};

/// El esquema de una base: sus tablas y su versión (`PRAGMA user_version`). Un archivo de otra
/// versión se descarta entero: sin migraciones.
pub trait Schema {
    const SQL: &'static str;
    const VERSION: i64;

    /// Acción adicional cuando `open` descarta una base de otra versión.
    fn on_reset(_path: &Path) {}
}

/// Conexión abierta a la base del esquema `S`.
pub struct Db<S> {
    conn: Connection,
    schema: PhantomData<S>,
}

impl<S: Schema> Db<S> {
    /// Abre o crea la base. Un esquema de otra versión se descarta y se empieza de cero.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        if version_of(path)?.is_some_and(|v| v != S::VERSION) {
            let _ = crate::index::remove_db(path);
            S::on_reset(path);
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
        tx.execute_batch(S::SQL)?;
        tx.execute_batch(super::batch::SCHEMA)?;
        tx.pragma_update(None, "user_version", S::VERSION)?;
        tx.commit()?;
        Ok(Self::wrap(conn))
    }

    /// Abre una base que ya existe, solo para leer en caliente, esperando como mucho `busy`.
    /// `None` si no se puede usar, por lo que sea: la memoria nunca traba a quien la consulta.
    pub fn open_existing(path: &Path, busy: Duration) -> Option<Self> {
        Self::open_read(path, busy).ok().flatten()
    }

    /// Como [`Self::open_existing`], pero distingue: `None` si la base no existe o está vacía, y un
    /// error si es de otra versión o no se puede leer.
    /// Solo lectura a propósito: una conexión que puede escribir crea y borra los archivos del
    /// WAL al abrir y cerrar, y eso costaba decenas de ms por consulta en Windows.
    pub fn open_read(path: &Path, busy: Duration) -> Result<Option<Self>> {
        if !path.is_file() {
            return Ok(None);
        }
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .with_context(|| format!("cannot open {}", path.display()))?;
        conn.busy_timeout(busy)?;
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .with_context(|| format!("cannot read {}", path.display()))?;
        match version {
            0 => Ok(None),
            v if v == S::VERSION => Ok(Some(Self::wrap(conn))),
            v => bail!("{} has another version ({v})", path.display()),
        }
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

    fn wrap(conn: Connection) -> Self {
        Self {
            conn,
            schema: PhantomData,
        }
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

    struct V1;
    impl Schema for V1 {
        const SQL: &'static str = "CREATE TABLE IF NOT EXISTS t(x INTEGER);";
        const VERSION: i64 = 1;
    }
    struct V2;
    impl Schema for V2 {
        const SQL: &'static str = "CREATE TABLE IF NOT EXISTS u(y INTEGER);";
        const VERSION: i64 = 2;
    }

    #[test]
    fn a_base_of_another_version_is_not_read_and_is_replaced_on_open() {
        let tmp = TempPath::new("memory-db");
        let path = tmp.join("x.db");
        let mut old = Db::<V1>::open(&path).unwrap();
        old.write(|c| Ok(c.execute("INSERT INTO t(x) VALUES (1)", [])?))
            .unwrap();
        drop(old);
        assert!(Db::<V1>::open_existing(&path, Duration::from_millis(50)).is_some());
        assert!(Db::<V2>::open_existing(&path, Duration::from_millis(50)).is_none());
        let read = |path: &Path| Db::<V2>::open_read(path, Duration::from_millis(50));
        assert!(read(&path).is_err());
        assert!(matches!(read(&tmp.join("falta.db")), Ok(None)));
        let (empty, broken) = (tmp.join("vacia.db"), tmp.join("rota.db"));
        std::fs::write(&empty, "").unwrap();
        std::fs::write(&broken, "esto no es SQLite ".repeat(100)).unwrap();
        assert!(matches!(read(&empty), Ok(None)));
        assert!(read(&broken).is_err());
        let new = Db::<V2>::open(&path).unwrap();
        let old_table: i64 = new
            .conn()
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE name = 't'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(old_table, 0, "la base vieja se descartó entera");
    }
}
