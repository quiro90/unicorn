//! Estado compartido de las fuentes externas en `~/.unicorn/tmp/sources.db` (SQLite):
//! caché de respuestas con TTL, salud de cada fuente e índice de documentos externos
//! (ver [`documents`]).
//!
//! Una fuente desactivada no se ofrece hasta que cambie el hash de su definición o se
//! pida un refresco (`unicorn sources --refresh`).
mod documents;

use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use xxhash_rust::xxh3::xxh3_128;

pub use documents::DEFAULT_LIMIT as DOCUMENT_LIMIT;

const FILE: &str = "sources.db";

/// Timeouts seguidos que desactivan una fuente.
pub const MAX_TIMEOUTS: u32 = 3;

/// Versión del esquema (`PRAGMA user_version`). Si el archivo es de otra, se recrea todo:
/// caché, salud y documentos indexados son descartables y no hay migraciones.
const SCHEMA_VERSION: i64 = 2;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS cache (
    source    TEXT NOT NULL,
    request   TEXT NOT NULL,
    body      BLOB NOT NULL,
    truncated INTEGER NOT NULL,
    content_type TEXT,
    expires   INTEGER NOT NULL,
    PRIMARY KEY (source, request)
);
CREATE TABLE IF NOT EXISTS health (
    source   TEXT PRIMARY KEY,
    disabled INTEGER NOT NULL,
    reason   TEXT NOT NULL,
    timeouts INTEGER NOT NULL,
    hash     TEXT NOT NULL
);";

/// Respuesta guardada en la caché.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cached {
    pub body: Vec<u8>,
    /// El cuerpo se cortó por el tope de bytes.
    pub truncated: bool,
    /// Tipo MIME de una respuesta web (las de MCP no lo tienen).
    pub content_type: Option<String>,
}

/// Estado de salud de una fuente para una definición concreta.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Health {
    pub disabled: bool,
    pub reason: String,
    pub timeouts: u32,
}

/// Hash de la definición de una fuente (comando, args, mapeo...): al cambiar, la fuente
/// vuelve a probarse aunque estuviera desactivada.
pub fn definition_hash(definition: &str) -> String {
    format!("{:032x}", xxh3_128(definition.as_bytes()))
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Deja el esquema al día. Va en una transacción con bloqueo de escritura: varios procesos
/// pueden abrir el archivo a la vez y ninguno debe borrar las tablas que otro acaba de
/// crear. Si el archivo es de otra versión, borra todo y lo marca con la actual.
fn prepare(conn: &mut Connection) -> Result<()> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let version: i64 = tx.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version != SCHEMA_VERSION {
        // los triggers e índices de `documents` caen con la tabla
        tx.execute_batch(
            "DROP TABLE IF EXISTS cache;
             DROP TABLE IF EXISTS health;
             DROP TABLE IF EXISTS documents_fts;
             DROP TABLE IF EXISTS documents;",
        )?;
        tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    }
    tx.execute_batch(SCHEMA)?;
    tx.execute_batch(documents::SCHEMA)?;
    tx.execute("DELETE FROM cache WHERE expires <= ?1", [now()])?;
    tx.commit()?;
    Ok(())
}

pub struct Store {
    conn: Mutex<Connection>,
    /// Bytes que puede ocupar el índice de documentos antes de expulsar los menos usados.
    document_limit: u64,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut conn = Connection::open(path)?;
        conn.busy_timeout(Duration::from_secs(5))?;
        prepare(&mut conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
            document_limit: DOCUMENT_LIMIT,
        })
    }

    /// Cambia el tope del índice de documentos (los tests usan uno chico).
    pub fn with_document_limit(mut self, bytes: u64) -> Self {
        self.document_limit = bytes;
        self
    }

    /// `~/.unicorn/tmp/sources.db`. Si no se puede abrir ni escribir (carpeta de solo lectura,
    /// sandbox), una caché en memoria: las fuentes responden igual, sin guardar nada.
    pub fn open_default() -> Result<Self> {
        let path = crate::index::temp_state_dir().join(FILE);
        match Self::open(&path).and_then(|s| s.writable().map(|()| s)) {
            Ok(store) => Ok(store),
            Err(e) => {
                eprintln!(
                    "unicorn: caché de fuentes en memoria ({}: {e})",
                    path.display()
                );
                Self::open(Path::new(":memory:"))
            }
        }
    }

    /// Comprueba que la base acepta escrituras (un archivo de solo lectura se abre igual).
    fn writable(&self) -> Result<()> {
        self.conn().execute_batch("BEGIN IMMEDIATE; ROLLBACK;")?;
        Ok(())
    }

    fn conn(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Respuesta vigente de `request` en `source`, si la hay.
    pub fn cache_get(&self, source: &str, request: &str) -> Result<Option<Cached>> {
        Ok(self
            .conn()
            .query_row(
                "SELECT body, truncated, content_type FROM cache WHERE source = ?1 AND request = ?2 AND expires > ?3",
                params![source, request, now()],
                |row| {
                    Ok(Cached {
                        body: row.get(0)?,
                        truncated: row.get(1)?,
                        content_type: row.get(2)?,
                    })
                },
            )
            .optional()?)
    }

    pub fn cache_put(
        &self,
        source: &str,
        request: &str,
        value: &Cached,
        ttl: Duration,
    ) -> Result<()> {
        let expires = now().saturating_add(i64::try_from(ttl.as_secs()).unwrap_or(i64::MAX));
        self.conn().execute(
            "INSERT OR REPLACE INTO cache (source, request, body, truncated, content_type, expires) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                source,
                request,
                value.body,
                value.truncated,
                value.content_type,
                expires
            ],
        )?;
        Ok(())
    }

    /// Salud de `source` para la definición `hash`; si cambió, parte de cero.
    pub fn health(&self, source: &str, hash: &str) -> Result<Health> {
        let stored = self
            .conn()
            .query_row(
                "SELECT disabled, reason, timeouts, hash FROM health WHERE source = ?1",
                [source],
                |row| {
                    Ok((
                        Health {
                            disabled: row.get(0)?,
                            reason: row.get(1)?,
                            timeouts: row.get(2)?,
                        },
                        row.get::<_, String>(3)?,
                    ))
                },
            )
            .optional()?;
        Ok(match stored {
            Some((health, stored_hash)) if stored_hash == hash => health,
            _ => Health::default(),
        })
    }

    /// La fuente puede ofrecerse a la IA.
    pub fn is_available(&self, source: &str, hash: &str) -> Result<bool> {
        Ok(!self.health(source, hash)?.disabled)
    }

    fn save(&self, source: &str, hash: &str, health: &Health) -> Result<()> {
        self.conn().execute(
            "INSERT OR REPLACE INTO health (source, disabled, reason, timeouts, hash) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![source, health.disabled, health.reason, health.timeouts, hash],
        )?;
        Ok(())
    }

    /// Una llamada exitosa corta la racha de timeouts.
    pub fn record_ok(&self, source: &str, hash: &str) -> Result<()> {
        let health = self.health(source, hash)?;
        if health.timeouts == 0 {
            return Ok(());
        }
        self.save(
            source,
            hash,
            &Health {
                timeouts: 0,
                ..health
            },
        )
    }

    /// Un timeout más; al llegar a [`MAX_TIMEOUTS`] seguidos la fuente se desactiva.
    pub fn record_timeout(&self, source: &str, hash: &str) -> Result<()> {
        let mut health = self.health(source, hash)?;
        health.timeouts += 1;
        if health.timeouts >= MAX_TIMEOUTS {
            health.disabled = true;
            health.reason = format!("{MAX_TIMEOUTS} timeouts seguidos");
        }
        self.save(source, hash, &health)
    }

    /// Desactiva la fuente (falla al arrancar, pide autenticación...).
    pub fn disable(&self, source: &str, hash: &str, reason: &str) -> Result<()> {
        let health = self.health(source, hash)?;
        self.save(
            source,
            hash,
            &Health {
                disabled: true,
                reason: reason.to_owned(),
                ..health
            },
        )
    }

    /// Reactiva todas las fuentes (`unicorn sources --refresh`).
    pub fn refresh(&self) -> Result<()> {
        self.conn().execute("DELETE FROM health", [])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Store {
        Store::open(Path::new(":memory:")).unwrap()
    }

    #[test]
    fn an_outdated_file_is_recreated() {
        let path = std::env::temp_dir().join(format!("unicorn-store-v1-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        {
            // esquema anterior: sin `content_type` ni versión
            let old = Connection::open(&path).unwrap();
            old.execute_batch(
                "CREATE TABLE cache (source TEXT NOT NULL, request TEXT NOT NULL, body BLOB NOT NULL,
                    truncated INTEGER NOT NULL, expires INTEGER NOT NULL, PRIMARY KEY (source, request));
                 INSERT INTO cache VALUES ('s', 'q', x'00', 0, 9999999999);",
            )
            .unwrap();
        }
        let store = Store::open(&path).unwrap();
        assert_eq!(store.cache_get("s", "q").unwrap(), None);
        let value = Cached {
            body: b"x".to_vec(),
            truncated: false,
            content_type: Some("text/plain".into()),
        };
        store
            .cache_put("s", "q", &value, Duration::from_secs(60))
            .unwrap();
        assert_eq!(store.cache_get("s", "q").unwrap(), Some(value));
        let version: i64 = store
            .conn()
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        drop(store);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn concurrent_opens_of_a_new_file_keep_the_schema() {
        let path =
            std::env::temp_dir().join(format!("unicorn-store-race-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let opens: Vec<_> = (0..8)
            .map(|_| {
                let path = path.clone();
                std::thread::spawn(move || {
                    let store = Store::open(&path).unwrap();
                    store
                        .conn()
                        .query_row("SELECT count(*) FROM health", [], |row| {
                            row.get::<_, i64>(0)
                        })
                        .unwrap()
                })
            })
            .collect();
        for open in opens {
            assert_eq!(open.join().unwrap(), 0);
        }
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn cache_returns_fresh_entries_only() {
        let store = store();
        let value = Cached {
            body: b"cuerpo".to_vec(),
            truncated: true,
            content_type: Some("text/html".to_owned()),
        };
        assert_eq!(store.cache_get("s", "q").unwrap(), None);
        store
            .cache_put("s", "q", &value, Duration::from_secs(60))
            .unwrap();
        assert_eq!(store.cache_get("s", "q").unwrap(), Some(value.clone()));
        assert_eq!(store.cache_get("otra", "q").unwrap(), None);

        store.cache_put("s", "q", &value, Duration::ZERO).unwrap();
        assert_eq!(store.cache_get("s", "q").unwrap(), None);
    }

    #[test]
    fn three_timeouts_in_a_row_disable_until_the_hash_changes() {
        let store = store();
        let hash = definition_hash("cmd a");
        for _ in 0..MAX_TIMEOUTS - 1 {
            store.record_timeout("mcp", &hash).unwrap();
        }
        assert!(store.is_available("mcp", &hash).unwrap());
        store.record_timeout("mcp", &hash).unwrap();
        assert!(!store.is_available("mcp", &hash).unwrap());
        assert!(
            store
                .health("mcp", &hash)
                .unwrap()
                .reason
                .contains("timeouts")
        );

        // Otra definición: vuelve a probarse.
        assert!(
            store
                .is_available("mcp", &definition_hash("cmd b"))
                .unwrap()
        );
    }

    #[test]
    fn ok_resets_the_streak_and_refresh_reenables() {
        let store = store();
        let hash = definition_hash("x");
        store.record_timeout("s", &hash).unwrap();
        store.record_timeout("s", &hash).unwrap();
        store.record_ok("s", &hash).unwrap();
        store.record_timeout("s", &hash).unwrap();
        assert!(store.is_available("s", &hash).unwrap());

        store.disable("s", &hash, "pide autenticación").unwrap();
        let health = store.health("s", &hash).unwrap();
        assert!(health.disabled && health.reason == "pide autenticación");
        store.refresh().unwrap();
        assert!(store.is_available("s", &hash).unwrap());
    }
}
