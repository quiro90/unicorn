//! Registro del ritmo de una corrida (`memory/sessions-pace.jsonl`, una línea por evento) para
//! medir en desarrollo. Solo escribe compilado con `--features dev-pace` (pruebas cortas,
//! `.litespec/docs/benchmarks.md`): sin el feature, [`trace`] no hace nada y el registro no está
//! en el binario.
use std::path::Path;

use super::pace::{Round, Signals};

/// Por qué terminaron las tandas de una corrida.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    feature = "dev-pace",
    derive(serde::Serialize),
    serde(rename_all = "snake_case")
)]
pub enum Stop {
    /// No quedó nada listo.
    Done,
    /// `pace` no dejó seguir: volvió la persona, se pasó el tiempo o la opción está apagada.
    Paced,
    /// Falló un bloque: lo reintenta la próxima corrida.
    Failed,
}

/// Un paso de la corrida.
#[cfg_attr(not(feature = "dev-pace"), allow(dead_code))]
#[cfg_attr(
    feature = "dev-pace",
    derive(serde::Serialize),
    serde(tag = "event", rename_all = "snake_case")
)]
pub enum Event<'a> {
    Start {
        ready: usize,
        while_away: bool,
    },
    Loaded {
        ms: u64,
        args: &'a [String],
    },
    Check {
        signals: Signals,
        start: bool,
    },
    Block {
        round: Round,
        ms: u64,
        ok: bool,
        notes: usize,
    },
    Round {
        round: Round,
        blocks: usize,
    },
    Stop {
        reason: Stop,
    },
}

/// El registro dentro de `memory/`.
#[cfg(feature = "dev-pace")]
pub const PACE_LOG: &str = "sessions-pace.jsonl";

/// Agrega `event` al registro de `dir`, con la hora en milisegundos (`at_ms`).
#[cfg(feature = "dev-pace")]
pub fn trace(dir: &Path, event: Event) {
    use std::io::Write;
    let at_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let Ok(mut line) = serde_json::to_value(&event) else {
        return;
    };
    line["at_ms"] = at_ms.into();
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(PACE_LOG));
    if let Ok(mut file) = file {
        let _ = writeln!(file, "{line}");
    }
}

#[cfg(not(feature = "dev-pace"))]
#[inline(always)]
pub fn trace(_dir: &Path, _event: Event) {}
