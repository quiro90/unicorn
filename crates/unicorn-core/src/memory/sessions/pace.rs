//! Ritmo de una corrida de la memoria de sesiones: si empieza otro bloque. Funciones puras (las
//! señales y el tiempo llegan de afuera) para probarlas sin sistema ni reloj.
//!
//! Una corrida tiene una tanda **base**, como siempre, y, si la persona no está, tandas
//! **extra** con el mismo `llama-server` cargado: lo que más demora la primera carga es el
//! tiempo muerto entre corridas (esperar el próximo disparo, recargar el modelo), no la
//! velocidad de cada bloque. La decisión se toma solo **entre bloques**: un bloque en curso
//! nunca se corta (se perdería y `llama-server` muerto parecería una caída de la GPU).
use std::time::Duration;

use crate::config::Sessions;
use crate::system::Power;

/// Sin teclado ni mouse este tiempo, la persona no está: leer o mirar un video sin tocar nada
/// unos minutos no debería contar. Con `dev-pace`, 1 minuto, para medir en pruebas cortas.
#[cfg(not(feature = "dev-pace"))]
pub const AWAY_AFTER: Duration = Duration::from_secs(10 * 60);
#[cfg(feature = "dev-pace")]
pub const AWAY_AFTER: Duration = Duration::from_secs(60);

/// Hasta cuándo, desde el inicio de la corrida, siguen las tandas extra: que la corrida sea
/// finita; la próxima tarea programada retoma. La tarea de Windows corta a las 3 h
/// (`installer/schedule.go`), con lugar para la tanda base y el bloque en curso.
pub const AWAY_BUDGET: Duration = Duration::from_secs(2 * 60 * 60);

/// Lo que se sabe de la máquina en este momento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "dev-pace", derive(serde::Serialize))]
pub struct Signals {
    /// Segundos sin entrada en la sesión del usuario; `None` si no se sabe.
    pub idle: Option<u64>,
    pub power: Power,
}

/// Una tanda de la corrida.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    feature = "dev-pace",
    derive(serde::Serialize),
    serde(rename_all = "snake_case")
)]
pub enum Round {
    /// La de siempre: hasta `max_blocks` o `max_minutes`.
    Base,
    /// Mientras la persona no está, hasta `AWAY_BUDGET`.
    Extra,
}

/// `true` si la persona no está: inactiva hace rato y la PC enchufada. Lo desconocido cuenta
/// como presente, que es lo de siempre.
pub fn away(signals: &Signals) -> bool {
    signals.power == Power::Ac && signals.idle.is_some_and(|s| s >= AWAY_AFTER.as_secs())
}

/// Si la tanda puede empezar otro bloque. `elapsed` es el tiempo desde el inicio de la corrida;
/// las señales se leen solo si hacen falta.
pub fn may_start(
    round: Round,
    elapsed: Duration,
    cfg: &Sessions,
    signals: impl FnOnce() -> Signals,
) -> bool {
    match round {
        Round::Base => elapsed < Duration::from_secs(cfg.max_minutes * 60),
        Round::Extra => cfg.while_away && elapsed < AWAY_BUDGET && away(&signals()),
    }
}

// ---- medición (`dev-pace`) ----

/// Un paso de la corrida, para medir el ritmo en desarrollo (ver [`trace`]).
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
        reason: &'static str,
    },
}

/// Registro del ritmo en `sessions-pace.jsonl`, una línea por evento. Solo existe compilado con
/// `--features dev-pace` (pruebas cortas, `.litespec/docs/benchmarks.md`): sin el feature no
/// hace nada y el registro no está en el binario.
#[cfg(feature = "dev-pace")]
pub fn trace(dir: &std::path::Path, event: Event) {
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
pub fn trace(_dir: &std::path::Path, _event: Event) {}

/// El registro de `trace` dentro de `memory/`.
#[cfg(feature = "dev-pace")]
pub const PACE_LOG: &str = "sessions-pace.jsonl";

#[cfg(test)]
mod tests {
    use super::*;

    fn signals(idle: Option<u64>, power: Power) -> Signals {
        Signals { idle, power }
    }

    #[test]
    fn away_needs_a_long_idle_and_known_mains_power() {
        let limit = AWAY_AFTER.as_secs();
        assert!(!away(&signals(Some(limit - 1), Power::Ac)));
        assert!(away(&signals(Some(limit), Power::Ac)));
        assert!(!away(&signals(None, Power::Ac)));
        assert!(!away(&signals(Some(limit), Power::Battery(90))));
        assert!(!away(&signals(Some(limit), Power::Unknown)));
    }

    #[test]
    fn the_base_round_keeps_its_minutes_and_ignores_the_signals() {
        let cfg = Sessions::default();
        let limit = Duration::from_secs(cfg.max_minutes * 60);
        let unused = || -> Signals { panic!("la tanda base no mira las señales") };
        assert!(may_start(
            Round::Base,
            limit - Duration::from_secs(1),
            &cfg,
            unused
        ));
        assert!(!may_start(Round::Base, limit, &cfg, unused));
    }

    #[test]
    fn an_extra_round_needs_the_option_the_budget_and_an_absent_person() {
        let mut cfg = Sessions::default();
        let gone = || signals(Some(AWAY_AFTER.as_secs()), Power::Ac);
        let here = || signals(Some(3), Power::Ac);
        let minute = Duration::from_secs(60);
        assert!(may_start(Round::Extra, minute, &cfg, gone));
        assert!(!may_start(Round::Extra, minute, &cfg, here));
        assert!(!may_start(Round::Extra, AWAY_BUDGET, &cfg, gone));
        cfg.while_away = false;
        assert!(!may_start(Round::Extra, minute, &cfg, gone));
    }
}
