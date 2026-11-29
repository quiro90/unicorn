//! Memoria de la búsqueda idéntica: repetir exactamente la misma búsqueda
//! entrega lo siguiente sin repetir lo ya entregado (un `--offset` implícito).
//!
//! Vive en `memory.db`, junto al índice (`.unicorn/`), como la caché semántica:
//! así `unicorn index` no la toca. La clave es un hash de la consulta normalizada y
//! de todos los parámetros que afectan al resultado más `UNICORN_SESSION`;
//! cualquier cambio es otra clave y se busca completo. Expira a los 30 minutos
//! sin uso y se descarta si la lista ordenada de candidatos ya no es la misma.
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};
use xxhash_rust::xxh3::xxh3_128;

use crate::{Query, Ranked};

const FILE: &str = "memory.db";
const TTL_SECS: i64 = 30 * 60;

/// Qué se entregó ya de una búsqueda.
pub struct Memory {
    conn: Connection,
    key: String,
    list: String,
    /// Resultados ya entregados para esta clave: el offset implícito.
    pub delivered: usize,
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

fn digest(text: &str) -> String {
    format!("{:032x}", xxh3_128(text.as_bytes()))
}

/// Clave de la búsqueda: `q` (con su `--offset` explícito) y `extra` (opciones de modelos).
fn key_of(q: &Query, extra: &str) -> String {
    let mut q = q.clone();
    q.text = q.text.split_whitespace().collect::<Vec<_>>().join(" ");
    let session = std::env::var("UNICORN_SESSION").unwrap_or_default();
    // las rutas de `q` son relativas al cwd y el estado puede ser compartido entre proyectos
    let cwd = std::env::current_dir().unwrap_or_default();
    let json = serde_json::to_string(&q).unwrap_or_default();
    digest(&format!("{session}\0{}\0{extra}\0{json}", cwd.display()))
}

/// Hash de la lista ordenada de candidatos (su ref canónica).
fn list_hash(ranked: &[Ranked]) -> String {
    let text: String = ranked
        .iter()
        .map(|r| format!("{}\n", r.candidate.origin.reference()))
        .collect();
    digest(&text)
}

impl Memory {
    /// Abre la memoria de `q`; `fresh` la reinicia. `ranked` es la lista completa, sin saltos.
    pub fn open(q: &Query, extra: &str, ranked: &[Ranked], fresh: bool) -> Result<Self> {
        let conn = Connection::open(crate::index::state_dir(q)?.join(FILE))?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS search_memory (
                key TEXT PRIMARY KEY, list TEXT NOT NULL,
                delivered INTEGER NOT NULL, used_at INTEGER NOT NULL
            ) WITHOUT ROWID;",
        )?;
        conn.execute(
            "DELETE FROM search_memory WHERE used_at < ?1",
            [now() - TTL_SECS],
        )?;
        let key = key_of(q, extra);
        let list = list_hash(ranked);
        let stored: Option<(String, i64)> = conn
            .query_row(
                "SELECT list, delivered FROM search_memory WHERE key = ?1",
                [&key],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let delivered = match stored {
            Some((stored_list, n)) if !fresh && stored_list == list => n as usize,
            _ => 0,
        };
        Ok(Self {
            conn,
            key,
            list,
            delivered,
        })
    }

    /// Guarda cuántos resultados lleva entregados la clave en total.
    pub fn record(&self, delivered: usize) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO search_memory (key, list, delivered, used_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![self.key, self.list, delivered as i64, now()],
        )?;
        Ok(())
    }
}
