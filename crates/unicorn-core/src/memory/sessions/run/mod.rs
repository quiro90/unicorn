//! Una corrida de la memoria de sesiones (`unicorn memory sessions`, la lanza la tarea
//! programada del Manager): verifica, explora los historiales (`ready`) y, si hay bloques listos,
//! los procesa por tandas (`round`, con el ritmo de `pace`): la base y, si la persona no está, más.
//! Quién responde cada bloque lo decide `engine`; el modelo local, si hizo falta, queda levantado
//! hasta el final y se cierra ahí: no queda nada residente.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use super::super::batch;
use super::super::explore::Lock;
pub use super::super::history::real_env;
use super::cloud;
use super::engine::Engine;
pub use super::model::{Backend, start_llama};
use super::pace::{Round, Signals};
use super::pipeline::Embed;
use super::ready::{Ready, blocks_in, explore};
use super::round::{self, Tally, process};
use super::store::{self, Store};
use super::topics::{self, Event as TopicEvent};
use crate::config::{SESSIONS_MB, Sessions};

/// Archivos de la memoria de sesiones dentro de `memory/`.
pub const DB: &str = "sessions.db";
const LOCK: &str = "sessions.lock";
/// Lo que mostró `recall` (solo agregar); la corrida lo integra y lo borra.
pub const EVENTS: &str = "sessions-events.jsonl";

/// Cómo terminó una corrida (lo lee el Manager de `last_run`).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RunStatus {
    /// La memoria de sesiones está apagada.
    Off,
    /// Falta `llama-server` o el modelo.
    Disabled,
    /// Nada listo.
    Idle,
    /// Había trabajo pero no recursos (batería o RAM).
    Skipped,
    /// Procesó: lo que queda si la corrida llega al final.
    #[default]
    Done,
}

/// El resultado de una corrida.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Summary {
    pub status: RunStatus,
    /// Por qué no procesó (`disabled` y `skipped`) o por qué se cortó (`done`).
    pub reason: Option<String>,
    pub sources: usize,
    pub blocks: usize,
    /// Los mismos bloques por quien respondió: un proveedor cloud o `local`.
    pub engines: BTreeMap<String, usize>,
    pub notes: usize,
    pub failed: usize,
    /// Bloques listos que quedaron para la próxima corrida.
    pub pending: usize,
    pub cleaned: usize,
    /// Flags del escalón al que bajó porque `llama-server` se cayó (también quedan en
    /// `[sessions] args` y en el estado `stepped_down`).
    pub stepped_down: Option<Vec<String>>,
    /// Tandas que siguieron a la base porque la persona no estaba (`pace`).
    pub extra_rounds: usize,
    /// Milisegundos levantando el modelo local (0 si no hizo falta) y procesando bloques: con
    /// `started` y `finished` separan carga, inferencia y espera.
    pub load_ms: u64,
    pub blocks_ms: u64,
    pub started: u64,
    pub finished: u64,
}

impl Summary {
    fn add(&mut self, tally: &Tally) {
        self.blocks += tally.blocks;
        for (by, blocks) in &tally.engines {
            *self.engines.entry(by.to_string()).or_default() += blocks;
        }
        self.notes += tally.notes;
        self.failed += tally.failed;
        self.blocks_ms += tally.busy.as_millis() as u64;
    }

    fn stopped(&mut self, status: RunStatus, reason: Option<String>) {
        self.status = status;
        self.reason = reason;
    }
}

/// `None` si ningún proveedor pudo.
pub type Cloud<'a> = &'a dyn Fn(&str, &str) -> Option<cloud::Reply>;

/// Lo que la corrida necesita de afuera (inyectado para probar sin red, modelo ni sistema).
pub struct Deps<'a> {
    /// Carpeta de usuario donde guardan sus historiales los agentes.
    pub home: &'a Path,
    /// Variables que mueven la carpeta de un agente (`real_env` en la corrida real).
    pub env: &'a dyn Fn(&str) -> Option<PathBuf>,
    pub embed: Embed<'a>,
    /// Pide las instrucciones y la conversación a los proveedores cloud (`cloud::Chain`); `None`
    /// si la persona no los activó.
    pub cloud: Option<Cloud<'a>>,
    /// Levanta el modelo: la URL del servidor y, si es propio, el proceso a cerrar.
    pub start: &'a dyn Fn(&Sessions, &Path) -> Result<Backend>,
    /// Guarda los flags de un escalón más bajo en `[sessions] args` del usuario.
    pub save_args: &'a dyn Fn(&[String]) -> Result<()>,
    /// Segundos Unix del inicio de la corrida.
    pub now: u64,
    /// Tiempo desde el inicio de la corrida (monótono).
    pub clock: &'a dyn Fn() -> Duration,
    /// RAM libre, leída en el momento de levantar el modelo.
    pub free_ram: &'a dyn Fn() -> Option<u64>,
    /// Inactividad y alimentación, leídas en el momento.
    pub signals: &'a dyn Fn() -> Signals,
}

impl Deps<'_> {
    /// Segundos Unix de ahora: el inicio más lo transcurrido (en una tanda extra, «sesión quieta
    /// 10 min» y la fecha de las notas no pueden quedar en la hora de inicio).
    pub(in super::super) fn now(&self) -> u64 {
        self.now + (self.clock)().as_secs()
    }
}

/// La memoria está en `dir` (`~/.unicorn/memory`). Falla si ya hay otra corrida.
pub fn run(dir: &Path, cfg: &Sessions, deps: &Deps) -> Result<Summary> {
    std::fs::create_dir_all(dir)?;
    let _lock = Lock::take(&dir.join(LOCK), "a session memory run")?;
    let mut summary = Summary {
        started: deps.now,
        ..Summary::default()
    };
    if !cfg.enabled {
        summary.stopped(RunStatus::Off, None);
        return Ok(summary);
    }
    let mut store = Store::open(&dir.join(DB))?;
    if let Some(reason) = missing(cfg) {
        summary.stopped(RunStatus::Disabled, Some(reason));
        return finish(&mut store, summary, deps.now);
    }
    integrate_events(dir, &mut store)?;
    let ready = explore(&mut store, deps.home, deps.env, deps.now)?;
    summary.sources = ready.len();
    summary.pending = blocks_in(&ready);
    if summary.pending == 0 {
        summary.stopped(RunStatus::Idle, None);
        return finish(&mut store, summary, deps.now);
    }
    work(dir, cfg, deps, &mut store, ready, &mut summary)?;
    summary.cleaned = store.write(|c| topics::cleanup(c, cfg.budget_mb << 20))?;
    if summary.cleaned > 0 {
        store.conn().execute_batch("PRAGMA incremental_vacuum")?;
    }
    finish(&mut store, summary, deps.now)
}

/// Corre las tandas y cierra el modelo, si se levantó; deja en `summary` lo que pasó.
fn work(
    dir: &Path,
    cfg: &Sessions,
    deps: &Deps,
    store: &mut Store,
    ready: Vec<Ready>,
    summary: &mut Summary,
) -> Result<()> {
    let ready_blocks = summary.pending;
    crate::dev_log!(
        sessions,
        start {
            ready: ready_blocks,
            while_away: cfg.while_away,
        }
    );
    let mut engine = Engine::new(dir, cfg, deps);
    let stop = rounds(store, &mut engine, ready, summary)?;
    crate::dev_log!(sessions, stop { reason: stop });
    summary.stepped_down = engine.stepped_down();
    summary.load_ms = engine.load().as_millis() as u64;
    Ok(())
}

/// Por qué terminaron las tandas de una corrida.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    feature = "dev-log",
    derive(serde::Serialize),
    serde(rename_all = "snake_case")
)]
enum Stop {
    /// No quedó nada listo.
    Done,
    /// `pace` no dejó seguir: volvió la persona, se pasó el tiempo o la opción está apagada.
    Paced,
    /// Falló un bloque: lo reintenta la próxima corrida.
    Failed,
    /// Hizo falta el modelo local y no se pudo levantar.
    NoLocal,
}

/// Las tandas: la base y, mientras `pace` lo permita, las extra, cada
/// una con su exploración y su plan. `summary.pending` queda con lo que había listo en la última
/// exploración menos lo que se hizo.
fn rounds(
    store: &mut Store,
    engine: &mut Engine,
    mut ready: Vec<Ready>,
    summary: &mut Summary,
) -> Result<Stop> {
    let deps = engine.deps;
    let mut round = Round::Base;
    loop {
        let tally = process(store, engine, &ready, deps.now(), round)?;
        crate::dev_log!(
            sessions,
            round {
                round,
                blocks: tally.blocks,
            }
        );
        summary.pending = blocks_in(&ready) - tally.blocks - tally.failed - tally.known;
        summary.add(&tally);
        if let Some(reason) = tally.no_local {
            // sin nada hecho es «había trabajo pero no recursos»; si no, lo guardado queda
            let status = match summary.blocks {
                0 => RunStatus::Skipped,
                _ => RunStatus::Done,
            };
            summary.stopped(status, Some(reason));
            return Ok(Stop::NoLocal);
        }
        // un bloque fallido espera a la próxima corrida: no se insiste con más tandas
        if tally.failed > 0 {
            return Ok(Stop::Failed);
        }
        if !round::may_start(engine, Round::Extra) {
            return Ok(if summary.pending == 0 {
                Stop::Done
            } else {
                Stop::Paced
            });
        }
        ready = explore(store, deps.home, deps.env, deps.now())?;
        if ready.is_empty() {
            summary.pending = 0;
            return Ok(Stop::Done);
        }
        round = Round::Extra;
        summary.extra_rounds += 1;
    }
}

/// Estado de la última corrida (lo muestra el Manager).
pub fn last(store: &Store) -> Option<Summary> {
    serde_json::from_str(&store::state(store.conn(), "last_run").ok()??).ok()
}

/// Lo que muestra el Manager de la memoria de sesiones.
#[derive(Debug, Clone, Serialize)]
pub struct Status {
    pub enabled: bool,
    pub server: Option<PathBuf>,
    pub model: Option<PathBuf>,
    pub args: Vec<String>,
    /// Qué falta para correr; `None` si está todo.
    pub missing: Option<String>,
    pub budget_mb: u64,
    /// Entre cuánto y cuánto puede ir `budget_mb`.
    pub budget_min: u64,
    pub budget_max: u64,
    pub while_away: bool,
    pub size_bytes: u64,
    pub projects: Vec<store::ProjectInfo>,
    /// PID de la corrida en curso.
    pub running: Option<u32>,
    pub last_run: Option<Summary>,
}

pub fn status(dir: &Path, cfg: &Sessions) -> Result<Status> {
    let store = Store::open_existing(&dir.join(DB), Duration::from_secs(2));
    let (projects, size_bytes, last_run) = match &store {
        Some(s) => (
            store::projects(s.conn())?,
            store::size_bytes(s.conn())?,
            last(s),
        ),
        None => (vec![], 0, None),
    };
    Ok(Status {
        enabled: cfg.enabled,
        server: cfg.server.clone(),
        model: cfg.model.clone(),
        args: cfg.args.clone(),
        missing: missing(cfg),
        budget_mb: cfg.budget_mb,
        budget_min: *SESSIONS_MB.start(),
        budget_max: *SESSIONS_MB.end(),
        while_away: cfg.while_away,
        size_bytes,
        projects,
        running: running(dir),
        last_run,
    })
}

/// Vacía la memoria de sesiones (la base y lo que mostró `recall`). Sigue activa: lo ya leído se
/// vuelve a procesar desde cero.
pub fn forget_all(dir: &Path) {
    let _ = crate::index::remove_db(&dir.join(DB));
    batch::forget(&dir.join(EVENTS));
}

/// PID de la corrida en curso, si hay una viva.
pub fn running(dir: &Path) -> Option<u32> {
    super::super::explore::holder(&dir.join(LOCK))
}

fn finish(store: &mut Store, mut summary: Summary, now: u64) -> Result<Summary> {
    summary.finished = now.max(crate::walk::unix_now());
    let text = serde_json::to_string(&summary)?;
    store.write(|c| store::set_state(c, "last_run", &text))?;
    Ok(summary)
}

/// Qué falta para correr; `None` si está todo.
fn missing(cfg: &Sessions) -> Option<String> {
    let exists = |p: &Option<PathBuf>| p.as_deref().is_some_and(Path::is_file);
    if !exists(&cfg.server) {
        return Some("llama-server not found".into());
    }
    if !exists(&cfg.model) {
        return Some("model not found".into());
    }
    None
}

/// Una línea de `sessions-events.jsonl`: `recall` mostró un tema.
#[derive(Debug, Serialize, Deserialize)]
pub struct Shown {
    pub topic: i64,
    pub session: String,
    pub at: u64,
}

/// Suma a la base lo que mostró `recall` desde la corrida anterior (ver [`batch`]).
fn integrate_events(dir: &Path, store: &mut Store) -> Result<()> {
    let pending = batch::take(&dir.join(EVENTS));
    store.write(|c| {
        for line in batch::claim(c, &pending)?.into_iter().flat_map(str::lines) {
            let Ok(shown) = serde_json::from_str::<Shown>(line) else {
                continue;
            };
            let clock: Option<i64> = c
                .query_row(
                    "SELECT p.clock FROM topics t JOIN projects p ON t.project = p.id WHERE t.id = ?1",
                    [shown.topic],
                    |r| r.get(0),
                )
                .ok();
            if let Some(clock) = clock {
                topics::record(c, shown.topic, TopicEvent::Retrieved, &shown.session, clock, shown.at)?;
            }
        }
        Ok(())
    })?;
    batch::finish(&pending);
    Ok(())
}

#[cfg(test)]
mod tests;
