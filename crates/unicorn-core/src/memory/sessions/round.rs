//! Una tanda: los bloques listos en el orden de `plan`, mientras `pace` deje empezar otro. La
//! decisión se toma entre bloques: el que está en curso siempre termina y se guarda.
use std::collections::BTreeMap;
use std::time::Duration;

use anyhow::Result;

use super::block::Block;
use super::engine::{Engine, Served};
use super::model::timed;
use super::pace::{self, Round};
use super::plan::plan;
use super::ready::{BLOCK_WORDS, Ready, ReadyBlock, pending_key, record, shape};
use super::store::{self, SourceRow, Store};
use super::topics::{self, Event as TopicEvent, NewNote};

/// Bloques fallidos seguidos tras los que la tanda se corta (el servidor no responde y no hay
/// escalón más bajo al que pasar).
const MAX_FAILED_IN_A_ROW: usize = 2;
/// Si `recall` mostró un tema y esta cantidad de segundos después se amplió, se usó.
const USED_WINDOW: u64 = 30 * 60;

/// Lo que hizo una tanda.
#[derive(Debug, Default)]
pub(super) struct Tally {
    pub blocks: usize,
    pub notes: usize,
    pub failed: usize,
    /// Bloques que ya se habían procesado desde otra fuente: no llegaron al modelo.
    pub known: usize,
    /// Bloques guardados por quien respondió.
    pub engines: BTreeMap<&'static str, usize>,
    /// Por qué no se pudo levantar el modelo local cuando hizo falta.
    pub no_local: Option<String>,
    /// Tiempo dentro de bloques.
    pub busy: Duration,
}

/// Cómo terminó un bloque.
enum Outcome {
    /// Guardado, con sus notas y quién respondió.
    Saved(usize, &'static str),
    /// Todo estaba ya procesado: solo se anotó de dónde viene y el avance.
    Known,
    /// El pedido falló: el resto de su historial espera (el offset avanza en orden).
    Failed,
    /// `llama-server` se cayó y no hay escalón más bajo: la tanda termina.
    Down,
    /// Nadie pudo intentarlo: sigue pendiente y la tanda termina.
    NoLocal(String),
}

/// Procesa una tanda con `engine` sobre lo que hay en `ready` a la hora `now`.
pub(super) fn process(
    store: &mut Store,
    engine: &mut Engine,
    ready: &[Ready],
    now: u64,
    round: Round,
) -> Result<Tally> {
    let order = plan(&shape(ready), now, engine.cfg.max_blocks);
    let mut tally = Tally::default();
    let mut progress = Progress::new(ready.len());
    for (index, count) in order {
        for _ in 0..count {
            if progress.stalled(index) {
                break;
            }
            if !may_start(engine, round) {
                return Ok(tally);
            }
            let i = progress.next(index);
            let (outcome, busy) = block(store, engine, &ready[index], i, now, round)?;
            tally.busy += busy;
            match outcome {
                Outcome::Saved(notes, by) => {
                    tally.blocks += 1;
                    *tally.engines.entry(by).or_default() += 1;
                    tally.notes += notes;
                    progress.ok();
                }
                Outcome::Known => tally.known += 1,
                Outcome::Failed => {
                    tally.failed += 1;
                    if progress.fail(index) {
                        return Ok(tally);
                    }
                }
                Outcome::Down => {
                    tally.failed += 1;
                    return Ok(tally);
                }
                Outcome::NoLocal(reason) => {
                    tally.no_local = Some(reason);
                    return Ok(tally);
                }
            }
        }
    }
    Ok(tally)
}

/// Si la tanda puede empezar otro bloque (`pace::may_start`). Si para decidir leyó las señales,
/// las deja en el registro de diagnóstico (`dev-log`).
pub(super) fn may_start(engine: &Engine, round: Round) -> bool {
    let deps = engine.deps;
    let mut read = None;
    let start = pace::may_start(round, (deps.clock)(), engine.cfg, || {
        *read.insert((deps.signals)())
    });
    if let Some(signals) = read {
        crate::dev_log!(sessions, check { signals, start });
    }
    start
}

/// Extrae y guarda el bloque `i` de `r`; devuelve cómo terminó y cuánto tardó, sin contar lo que
/// tardó en levantarse el modelo.
fn block(
    store: &mut Store,
    engine: &mut Engine,
    r: &Ready,
    i: usize,
    now: u64,
    round: Round,
) -> Result<(Outcome, Duration)> {
    let clock = engine.deps.clock;
    let origin = r.origin();
    let unseen = unseen(store, r, &r.blocks[i])?;
    if unseen.messages.is_empty() {
        commit(store, r, i, None, now)?;
        return Ok((Outcome::Known, Duration::ZERO));
    }
    let loaded = engine.load();
    let (served, took) = timed(clock, || engine.extract(&unseen, &origin, store));
    let served = served?;
    let busy = took.saturating_sub(engine.load() - loaded);
    crate::dev_log!(
        sessions,
        block {
            round,
            ms: busy.as_millis() as u64,
            by: match &served {
                Served::Notes(_, by) => Some(*by),
                _ => None,
            },
            notes: match &served {
                Served::Notes(notes, _) => notes.len(),
                _ => 0,
            },
        }
    );
    let outcome = match served {
        Served::Down => Outcome::Down,
        Served::Failed => Outcome::Failed,
        Served::NoLocal(reason) => Outcome::NoLocal(reason),
        Served::Notes(notes, by) => {
            let count = notes.len();
            commit(store, r, i, Some(notes), now)?;
            Outcome::Saved(count, by)
        }
    };
    Ok((outcome, busy))
}

/// Lo que sigue siendo nuevo de un bloque: otra fuente de esta misma corrida pudo traer una copia
/// después de explorar.
fn unseen(store: &Store, r: &Ready, ready: &ReadyBlock) -> Result<Block> {
    let mut index = store::index(store.conn(), ready.project, &r.reading)?;
    let items = ready.items.iter().filter(|p| p.project == ready.project);
    let fresh = index.unseen(&r.reading, items.map(|p| &p.item));
    Ok(ready.block.only(&fresh, BLOCK_WORDS))
}

/// Guarda el bloque `i` de `r` en una transacción: sus mensajes con su procedencia, las notas
/// (`None` si no hubo nada que extraer) y el avance. Si era el último de un historial leído
/// entero, el historial queda al día.
fn commit(
    store: &mut Store,
    r: &Ready,
    i: usize,
    notes: Option<Vec<NewNote>>,
    now: u64,
) -> Result<()> {
    let ready = &r.blocks[i];
    let up_to_date = i + 1 == r.blocks.len() && r.complete;
    let row = SourceRow {
        head_hash: r.head_hash,
        offset: ready.next,
        // si no, tamaño y fecha en 0 para que la próxima corrida lo vuelva a mirar
        size: if up_to_date { r.size } else { 0 },
        modified: if up_to_date { r.modified } else { 0 },
        reread: r.reread && !up_to_date,
    };
    store.write(|c| {
        let source = store::set_source(c, &r.reading, row)?;
        let messages = record(c, source, &r.reading, &ready.items)?;
        if let Some(mut notes) = notes {
            notes
                .iter_mut()
                .for_each(|n| n.block = messages.first().copied());
            save_notes(c, ready.project, notes, now)?;
            store::tick(c, ready.project)?;
        }
        if up_to_date {
            store::clear_state(c, &pending_key(&r.reading.path))?;
        }
        Ok(())
    })
}

/// Las notas de un bloque en sus temas; si `recall` había mostrado el tema hace poco, cuenta
/// como usado.
fn save_notes(c: &rusqlite::Connection, project: i64, notes: Vec<NewNote>, now: u64) -> Result<()> {
    let clock = store::clock(c, project)?;
    for note in notes {
        let session = note.session.clone();
        let saved = topics::save(c, project, note, topics::JOIN)?;
        let shown = topics::last_retrieved(c, saved.topic)?;
        if shown.is_some_and(|at| now.saturating_sub(at) <= USED_WINDOW) {
            topics::record(c, saved.topic, TopicEvent::Used, &session, clock, now)?;
        }
    }
    Ok(())
}

/// Por historial, el próximo bloque y si quedó atascado; y los fallos seguidos de la tanda.
struct Progress {
    /// Un historial puede volver en el plan: sigue desde el bloque donde quedó.
    next: Vec<usize>,
    /// Tras un fallo, el resto de ese historial espera: el offset tiene que avanzar en orden.
    stalled: Vec<bool>,
    failed_in_a_row: usize,
}

impl Progress {
    fn new(sources: usize) -> Self {
        Progress {
            next: vec![0; sources],
            stalled: vec![false; sources],
            failed_in_a_row: 0,
        }
    }

    fn stalled(&self, source: usize) -> bool {
        self.stalled[source]
    }

    /// El bloque que sigue de `source` (y avanza).
    fn next(&mut self, source: usize) -> usize {
        let i = self.next[source];
        self.next[source] += 1;
        i
    }

    fn ok(&mut self) {
        self.failed_in_a_row = 0;
    }

    /// Anota un fallo de `source`; `true` si hay que cortar la tanda.
    fn fail(&mut self, source: usize) -> bool {
        self.stalled[source] = true;
        self.failed_in_a_row += 1;
        self.failed_in_a_row >= MAX_FAILED_IN_A_ROW
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_stalls_its_history_and_two_in_a_row_end_the_round() {
        let mut p = Progress::new(3);
        assert_eq!((p.next(0), p.next(0)), (0, 1));
        assert!(!p.fail(0));
        assert!(p.stalled(0) && !p.stalled(1));
        p.ok();
        assert!(!p.fail(1));
        assert!(p.fail(2));
    }
}
