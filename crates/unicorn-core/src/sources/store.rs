//! Estado compartido de las fuentes web en `~/.unicorn/tmp/sources.db` (SQLite):
//! caché de respuestas con TTL y salud de cada fuente.
//!
//! Una fuente desactivada no se ofrece hasta que pase [`DISABLED_FOR`] o cambie el hash de su
//! definición.

use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use xxhash_rust::xxh3::xxh3_128;

const FILE: &str = "sources.db";

/// Timeouts seguidos que desactivan una fuente.
pub const MAX_TIMEOUTS: u32 = 3;

/// Tiempo que una fuente desactivada queda fuera antes de volver a probarse.
pub const DISABLED_FOR: Duration = Duration::from_secs(60 * 60);

/// Versión del esquema (`PRAGMA user_version`). Si el archivo es de otra, se recrea todo:
/// caché y salud son descartables.
const SCHEMA_VERSION: i64 = 3;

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
CREATE TABLE IF NOT EXISTS api_penalty (
    source TEXT PRIMARY KEY,
    reason TEXT NOT NULL,
    expires INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS health (
    source   TEXT PRIMARY KEY,
    disabled INTEGER NOT NULL,
    reason   TEXT NOT NULL,
    timeouts INTEGER NOT NULL,
    hash     TEXT NOT NULL,
    since    INTEGER NOT NULL
);";

/// Respuesta guardada en la caché.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cached {
    pub body: Vec<u8>,
    /// El cuerpo se cortó por el tope de bytes.
    pub truncated: bool,
    /// Tipo MIME de la respuesta.
    pub content_type: Option<String>,
}

/// Estado de salud de una fuente para una definición concreta.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Health {
    pub disabled: bool,
    pub reason: String,
    pub timeouts: u32,
}

/// Hash de la definición de una fuente: al cambiar, la fuente vuelve a probarse aunque
/// estuviera desactivada.
pub fn definition_hash(definition: &str) -> String {
    format!("{:032x}", xxh3_128(definition.as_bytes()))
}

fn now() -> i64 {
    crate::walk::unix_now() as i64
}

/// Deja el esquema al día. Va en una transacción con bloqueo de escritura: varios procesos
/// pueden abrir el archivo a la vez y ninguno debe borrar las tablas que otro acaba de
/// crear. Si el archivo es de otra versión, borra todo y lo marca con la actual.
fn prepare(conn: &mut Connection) -> Result<()> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let version: i64 = tx.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version != SCHEMA_VERSION {
        tx.execute_batch(
            "DROP TABLE IF EXISTS cache;
             DROP TABLE IF EXISTS api_penalty;
             DROP TABLE IF EXISTS health;",
        )?;
        tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    }
    tx.execute_batch(SCHEMA)?;
    tx.execute("DELETE FROM cache WHERE expires <= ?1", [now()])?;
    tx.commit()?;
    Ok(())
}

pub struct Store {
    conn: Mutex<Connection>,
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
        })
    }

    /// `~/.unicorn/tmp/sources.db`. Si no se puede abrir ni escribir (carpeta de solo lectura,
    /// sandbox), una caché en memoria: las fuentes responden igual, sin guardar nada.
    pub fn open_default() -> Result<Self> {
        let path = crate::index::temp_state_dir().join(FILE);
        match Self::open(&path).and_then(|s| s.writable().map(|()| s)) {
            Ok(store) => Ok(store),
            Err(e) => {
                // las fuentes responden igual: a la IA no le sirve el aviso; la causa se busca
                // en el registro de diagnóstico
                crate::dev_log!(
                    net,
                    cache_in_memory {
                        path: path.display().to_string(),
                        error: format!("{e:#}"),
                    }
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

    pub fn api_penalty(&self, source: &str) -> Result<Option<(String, i64)>> {
        Ok(self
            .conn()
            .query_row(
                "SELECT reason, expires FROM api_penalty WHERE source = ?1 AND expires > ?2",
                params![source, now()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?)
    }

    pub(super) fn pause_api(&self, source: &str, reason: &str, duration: Duration) -> Result<()> {
        let expires = now().saturating_add(i64::try_from(duration.as_secs()).unwrap_or(i64::MAX));
        self.conn().execute(
            "INSERT INTO api_penalty VALUES (?1, ?2, ?3) ON CONFLICT(source) DO UPDATE
             SET expires = excluded.expires, reason = excluded.reason WHERE excluded.expires >= api_penalty.expires",
            params![source, reason, expires],
        )?;
        Ok(())
    }

    /// Levanta la pausa de `source`: la persona corrigió la clave o comprobó que funciona.
    pub fn resume_api(&self, source: &str) -> Result<()> {
        self.conn()
            .execute("DELETE FROM api_penalty WHERE source = ?1", [source])?;
        Ok(())
    }

    fn conn(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// La comparación del cuerpo conserva cualquier respuesta nueva escrita en paralelo.
    pub(super) fn discard_response(&self, source: &str, request: &str, body: &[u8]) -> Result<()> {
        self.conn().execute(
            "DELETE FROM cache WHERE source = ?1 AND request = ?2 AND body = ?3",
            params![source, request, body],
        )?;
        Ok(())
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
                "SELECT disabled, reason, timeouts, hash, since FROM health WHERE source = ?1",
                [source],
                |row| {
                    Ok((
                        Health {
                            disabled: row.get(0)?,
                            reason: row.get(1)?,
                            timeouts: row.get(2)?,
                        },
                        row.get::<_, String>(3)?,
                        row.get::<_, i64>(4)?,
                    ))
                },
            )
            .optional()?;
        let expired = |since: i64| now() - since >= DISABLED_FOR.as_secs() as i64;
        Ok(match stored {
            Some((health, stored_hash, since))
                if stored_hash == hash && !(health.disabled && expired(since)) =>
            {
                health
            }
            _ => Health::default(),
        })
    }

    /// La fuente puede ofrecerse a la IA.
    #[cfg(test)]
    pub fn is_available(&self, source: &str, hash: &str) -> Result<bool> {
        Ok(!self.health(source, hash)?.disabled)
    }

    fn save(&self, source: &str, hash: &str, health: &Health) -> Result<()> {
        self.conn().execute(
            "INSERT OR REPLACE INTO health (source, disabled, reason, timeouts, hash, since) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![source, health.disabled, health.reason, health.timeouts, hash, now()],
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

    /// Desactiva la fuente (pide autenticación, rechaza las consultas...).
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
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Store {
        Store::open(Path::new(":memory:")).unwrap()
    }

    #[test]
    fn api_penalty_survives_reopen_and_shorter_overlapping_failures() {
        let path = std::env::temp_dir().join(format!("unicorn-penalty-{}.db", std::process::id()));
        let store = Store::open(&path).unwrap();
        store
            .pause_api("brave", "rate limited", Duration::from_secs(3600))
            .unwrap();
        let second = Store::open(&path).unwrap();
        second
            .pause_api("brave", "timeout", Duration::from_secs(60))
            .unwrap();
        let (reason, until) = second.api_penalty("brave").unwrap().unwrap();
        assert_eq!(reason, "rate limited");
        assert!(until >= now() + 3598);
        assert!(second.api_penalty("brave-answers").unwrap().is_none());
        store
            .conn()
            .execute("UPDATE api_penalty SET expires = ?1", [now()])
            .unwrap();
        assert!(second.api_penalty("brave").unwrap().is_none());
        // levantar una no toca a las demás
        for name in ["brave", "exa"] {
            store
                .pause_api(name, "quota", Duration::from_secs(60))
                .unwrap();
        }
        second.resume_api("brave").unwrap();
        assert!(store.api_penalty("brave").unwrap().is_none());
        assert!(store.api_penalty("exa").unwrap().is_some());
        drop(second);
        drop(store);
        std::fs::remove_file(path).unwrap();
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
            store.record_timeout("web", &hash).unwrap();
        }
        assert!(store.is_available("web", &hash).unwrap());
        store.record_timeout("web", &hash).unwrap();
        assert!(!store.is_available("web", &hash).unwrap());
        assert!(
            store
                .health("web", &hash)
                .unwrap()
                .reason
                .contains("timeouts")
        );

        // Otra definición: vuelve a probarse.
        assert!(
            store
                .is_available("web", &definition_hash("cmd b"))
                .unwrap()
        );
    }

    #[test]
    fn ok_resets_the_streak_and_disable_holds() {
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
    }
}
