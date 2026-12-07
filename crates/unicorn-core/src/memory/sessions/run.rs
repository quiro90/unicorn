//! Una corrida de la memoria de sesiones (`unicorn memory sessions`, la lanza la tarea
//! programada del Manager): verifica, explora los historiales, arma los bloques listos y, solo
//! si hay alguno, levanta el modelo una vez, los procesa en lote y lo cierra. Es un proceso
//! corto: no queda nada residente.
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::Result;
use serde::{Deserialize, Serialize};

use super::super::explore::Lock;
pub use super::super::history::real_env;
use super::super::history::{self, Source};
use super::block::{self, Block};
use super::llm::Chat;
use super::pipeline::{self, Embed, Origin};
use super::redact::redact;
use super::store::{self, SourceRow, Store};
use super::topics::{self, Event};
use super::transcript::{self, Message};
use crate::config::Sessions;

/// Archivos de la memoria de sesiones dentro de `memory/`.
pub const DB: &str = "sessions.db";
const LOCK: &str = "sessions.lock";
/// Lo que mostró `recall` (solo agregar); la corrida lo integra y lo borra.
pub const EVENTS: &str = "sessions-events.jsonl";

/// Palabras de un bloque, aproximadas: se corta entre intercambios, así que unos quedan más
/// cortos y alguno un poco más largo. Con 5.000 casi todos entran en el contexto de 16K con
/// lugar para el prompt y la respuesta; el que no entra se achica (`pipeline::fit`).
pub const BLOCK_WORDS: usize = 5_000;
/// Una sesión quieta este tiempo ya se puede procesar aunque el bloque no esté lleno.
const IDLE: u64 = 10 * 60;
/// Lo pendiente más viejo que esto se procesa igual (sesiones que nunca quedan quietas).
const MAX_PENDING_AGE: u64 = 4 * 60 * 60;
/// Si `recall` mostró un tema y esta cantidad de segundos después se amplió, se usó.
const USED_WINDOW: u64 = 30 * 60;
/// Bloques fallidos seguidos tras los que el lote se corta (el servidor no responde y no hay
/// escalón más bajo al que pasar).
const MAX_FAILED_IN_A_ROW: usize = 2;
/// Margen de RAM libre por encima del tamaño del modelo.
const RAM_MARGIN: u64 = 1 << 30;
/// Batería desde la que no se procesa (sin cargador).
const LOW_BATTERY: u8 = 30;
/// Contexto de `llama-server`: un bloque acortado y la respuesta entran con holgura.
const CONTEXT: usize = 16_384;
/// Un historial tocado en este lapso es reciente (hoy y ayer): va primero porque es lo que se
/// retoma. Lo demás es atraso y va del más viejo, porque los agentes borran sus historiales
/// (Claude Code y Gemini CLI a los 30 días por defecto).
const RECENT: u64 = 48 * 60 * 60;

/// Cómo terminó una corrida.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Summary {
    /// `off`, `disabled`, `skipped`, `idle` o `done`.
    pub status: String,
    /// Por qué no procesó (`disabled` y `skipped`).
    pub reason: Option<String>,
    pub sources: usize,
    pub blocks: usize,
    pub notes: usize,
    pub failed: usize,
    /// Bloques listos que quedaron para la próxima corrida.
    pub pending: usize,
    pub cleaned: usize,
    /// Flags del escalón al que bajó porque `llama-server` se cayó (también quedan en
    /// `[sessions] args` y en el estado `stepped_down`).
    pub stepped_down: Option<Vec<String>>,
    pub started: u64,
    pub finished: u64,
}

/// Lo que la corrida necesita de afuera (inyectado para probar sin red, modelo ni sistema).
pub struct Deps<'a> {
    /// Carpeta de usuario donde guardan sus historiales los agentes.
    pub home: &'a Path,
    /// Variables que mueven la carpeta de un agente (`real_env` en la corrida real).
    pub env: &'a dyn Fn(&str) -> Option<PathBuf>,
    pub embed: Embed<'a>,
    /// Levanta el modelo: la URL del servidor y, si es propio, el proceso a cerrar.
    pub start: &'a dyn Fn(&Sessions, &Path) -> Result<Backend>,
    /// Guarda los flags de un escalón más bajo en `[sessions] args` del usuario.
    pub save_args: &'a dyn Fn(&[String]) -> Result<()>,
    /// Segundos Unix de ahora.
    pub now: u64,
    pub free_ram: Option<u64>,
    /// Porcentaje de batería si está sin cargador.
    pub battery: Option<u8>,
}

/// El modelo levantado.
pub struct Backend {
    pub base: String,
    pub server: Option<super::server::Server>,
}

impl Backend {
    /// `true` si el servidor se cayó: el proceso propio terminó o, si no es propio, ya no
    /// contesta `/health`.
    fn crashed(&mut self) -> bool {
        match &mut self.server {
            Some(server) => !server.alive(),
            None => !super::server::healthy(&self.base),
        }
    }
}

/// `llama-server` de la configuración, con los flags de la calibración.
pub fn start_llama(cfg: &Sessions, dir: &Path) -> Result<Backend> {
    let launch = super::server::Launch {
        binary: cfg.server.clone().unwrap_or_default(),
        model: cfg.model.clone().unwrap_or_default(),
        context: CONTEXT,
        threads: None,
        extra: cfg.args.clone(),
        log: dir.join("llama-server.log"),
    };
    let server = super::server::Server::start(&launch)?;
    Ok(Backend {
        base: server.base.clone(),
        server: Some(server),
    })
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
        summary.status = "off".into();
        return Ok(summary);
    }
    let mut store = Store::open(&dir.join(DB))?;
    if let Some(reason) = missing(cfg) {
        summary.status = "disabled".into();
        summary.reason = Some(reason);
        return finish(&mut store, summary, deps.now);
    }
    integrate_events(dir, &mut store)?;
    let ready = explore(&mut store, deps)?;
    summary.sources = ready.len();
    let total: usize = ready.iter().map(|r| r.blocks.len()).sum();
    if total == 0 {
        summary.status = "idle".into();
        return finish(&mut store, summary, deps.now);
    }
    if let Some(reason) = no_resources(cfg, deps) {
        summary.status = "skipped".into();
        summary.reason = Some(reason);
        summary.pending = total;
        return finish(&mut store, summary, deps.now);
    }
    let shape: Vec<(u64, usize)> = ready.iter().map(|r| (r.modified, r.blocks.len())).collect();
    let order = plan(&shape, deps.now, cfg.max_blocks);
    process(dir, cfg, deps, &mut store, &ready, &order, &mut summary)?;
    summary.pending = total - summary.blocks - summary.failed;
    summary.cleaned = store.write(|c| topics::cleanup(c, cfg.budget_mb << 20))?;
    if summary.cleaned > 0 {
        store.conn().execute_batch("PRAGMA incremental_vacuum")?;
    }
    summary.status = "done".into();
    finish(&mut store, summary, deps.now)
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
    let _ = std::fs::remove_file(dir.join(EVENTS));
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

/// Por qué no conviene levantar el modelo ahora; `None` si se puede.
fn no_resources(cfg: &Sessions, deps: &Deps) -> Option<String> {
    if deps.battery.is_some_and(|b| b < LOW_BATTERY) {
        return Some("low battery".into());
    }
    let model = cfg
        .model
        .as_deref()
        .and_then(|m| std::fs::metadata(m).ok())
        .map_or(0, |m| m.len());
    if deps.free_ram.is_some_and(|free| free < model + RAM_MARGIN) {
        return Some("not enough free RAM".into());
    }
    None
}

// ---- exploración ----

/// Un historial con bloques listos.
struct Ready {
    source: Source,
    path: String,
    project: i64,
    session: String,
    /// Fecha del archivo (para procesar lo reciente primero).
    modified: u64,
    head_hash: u64,
    size: u64,
    /// Cada bloque con el offset donde sigue el historial después de él.
    blocks: Vec<(Block, u64)>,
    /// `true` si después del último bloque no queda nada sin leer.
    complete: bool,
}

/// Compara cada historial con lo guardado y arma los bloques listos. Lo que no tiene nada
/// listo queda como estaba (o anotado, si solo cambió su fecha).
fn explore(store: &mut Store, deps: &Deps) -> Result<Vec<Ready>> {
    let mut out = Vec::new();
    for source in history::discover(deps.home, deps.env) {
        let path = source.path.to_string_lossy().to_string();
        let Some((size, modified)) = transcript::stamp(&source) else {
            continue;
        };
        let row = store::source(store.conn(), &path)?;
        if row.is_some_and(|r| r.size == size && r.modified == modified) {
            continue;
        }
        let head_hash = transcript::head_hash(&source);
        // un historial reemplazado o achicado se relee entero; lo ya visto se reconoce
        let (offset, reread) = match row {
            Some(r) if r.head_hash == head_hash && r.offset <= size => (r.offset, false),
            Some(_) => (0, true),
            None => (0, false),
        };
        let Ok((messages, end)) = transcript::read(&source, offset) else {
            continue;
        };
        let messages = fresh(store, &path, messages, reread)?;
        let unchanged = SourceRow {
            head_hash,
            offset: end,
            size,
            modified,
        };
        let Some(first) = messages.first() else {
            store.write(|c| store::set_source(c, &path, unchanged))?;
            continue;
        };
        let root = crate::stats::project_root(&first.cwd);
        let root = root.to_string_lossy().to_string();
        let (project, excluded) = store.write(|c| {
            Ok((
                store::project_id(c, &root, true)?.expect("proyecto recién creado"),
                store::is_excluded(c, &root)?,
            ))
        })?;
        if excluded || first.cwd.as_os_str().is_empty() {
            store.write(|c| store::set_source(c, &path, unchanged))?;
            continue;
        }
        let pending_since = pending_since(store, &path, deps.now)?;
        let quiet = deps.now.saturating_sub(modified) >= IDLE;
        let old = deps.now.saturating_sub(pending_since) >= MAX_PENDING_AGE;
        let (blocks, complete) = ready_blocks(&messages, end, quiet || old);
        if blocks.is_empty() {
            // nada listo: se anota cuándo empezó a esperar, sin avanzar el offset
            store.write(|c| {
                store::set_source(
                    c,
                    &path,
                    SourceRow {
                        head_hash,
                        offset,
                        size: 0,
                        modified: 0,
                    },
                )
            })?;
            continue;
        }
        out.push(Ready {
            session: session_id(&source),
            source,
            path,
            project,
            modified,
            head_hash,
            size,
            blocks,
            complete,
        });
    }
    Ok(out)
}

/// Los mensajes nuevos con los secretos censurados; si se relee desde 0, sin los ya vistos.
fn fresh(store: &Store, path: &str, messages: Vec<Message>, reread: bool) -> Result<Vec<Message>> {
    let mut out = Vec::with_capacity(messages.len());
    for mut m in messages {
        if reread && store::seen(store.conn(), path, m.hash())? {
            continue;
        }
        m.text = redact(&m.text);
        out.push(m);
    }
    Ok(out)
}

/// Desde cuándo espera lo pendiente de un historial (lo anota la primera vez).
fn pending_since(store: &mut Store, path: &str, now: u64) -> Result<u64> {
    let key = format!("pending:{path}");
    store.write(|c| match store::state(c, &key)? {
        Some(v) => Ok(v.parse().unwrap_or(now)),
        None => {
            store::set_state(c, &key, &now.to_string())?;
            Ok(now)
        }
    })
}

/// Los bloques que ya se pueden procesar: todos si la sesión está quieta o lo pendiente es
/// viejo; si no, solo los completos (el último puede seguir creciendo).
fn ready_blocks(messages: &[Message], end: u64, all: bool) -> (Vec<(Block, u64)>, bool) {
    let blocks = block::split(messages, BLOCK_WORDS);
    let take = if all {
        blocks.len()
    } else {
        blocks.len().saturating_sub(1)
    };
    let mut out = Vec::with_capacity(take);
    for i in 0..take {
        let next = blocks
            .get(i + 1)
            .and_then(|b| b.messages.first())
            .map_or(end, |m| m.offset);
        out.push((blocks[i].clone(), next));
    }
    (out, take == blocks.len())
}

/// Id de la sesión: el nombre del historial sin extensión.
pub fn session_id(source: &Source) -> String {
    source
        .path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default()
}

// ---- proceso ----

/// Procesa los bloques en el orden de `order` (ver `plan`) hasta los topes, con el modelo
/// levantado una sola vez. Si `llama-server` se cae, baja un escalón de la calibración y
/// reintenta el bloque.
#[allow(clippy::too_many_arguments)]
fn process(
    dir: &Path,
    cfg: &Sessions,
    deps: &Deps,
    store: &mut Store,
    ready: &[Ready],
    order: &[(usize, usize)],
    summary: &mut Summary,
) -> Result<()> {
    let mut cfg = cfg.clone();
    let mut backend = (deps.start)(&cfg, dir)?;
    let started = Instant::now();
    let deadline = Duration::from_secs(cfg.max_minutes * 60);
    let mut failed_in_a_row = 0;
    // un historial puede volver en el plan: sigue desde el bloque donde quedó
    let mut cursor = vec![0usize; ready.len()];
    // tras un fallo, el resto de ese historial espera: el offset tiene que avanzar en orden
    let mut stalled = vec![false; ready.len()];
    'sources: for &(index, count) in order {
        let r = &ready[index];
        for _ in 0..count {
            if stalled[index] {
                continue 'sources;
            }
            if summary.blocks >= cfg.max_blocks || started.elapsed() >= deadline {
                break 'sources;
            }
            let i = cursor[index];
            cursor[index] += 1;
            let (block, next) = &r.blocks[i];
            let origin = Origin {
                agent: r.source.agent.name(),
                session: &r.session,
            };
            let extracted = loop {
                let chat = Chat::new(
                    &backend.base,
                    "local",
                    pipeline::MAX_TOKENS,
                    pipeline::TIMEOUT,
                );
                let extracted = pipeline::extract_block(block, &origin, &chat, deps.embed, true);
                if extracted.error.is_none() || !backend.crashed() {
                    break extracted;
                }
                // el proceso caído ya no tiene nada que cerrar: se reemplaza por el del escalón
                match step_down(dir, &mut cfg, deps, store)? {
                    Some(lower) => backend = lower,
                    None => {
                        // sin escalón más bajo, lo que queda espera a la próxima corrida
                        summary.failed += 1;
                        break 'sources;
                    }
                }
                summary.stepped_down = Some(cfg.args.clone());
            };
            if extracted.error.is_some() {
                summary.failed += 1;
                failed_in_a_row += 1;
                if failed_in_a_row >= MAX_FAILED_IN_A_ROW {
                    break 'sources;
                }
                stalled[index] = true;
                continue 'sources;
            }
            failed_in_a_row = 0;
            let last = i + 1 == r.blocks.len();
            let row = SourceRow {
                head_hash: r.head_hash,
                offset: *next,
                // incompleto: tamaño y fecha en 0 para que la próxima corrida lo vuelva a mirar
                size: if last && r.complete { r.size } else { 0 },
                modified: if last && r.complete { r.modified } else { 0 },
            };
            summary.notes += extracted.notes.len();
            store.write(|c| {
                save_block(c, r, block, extracted.notes, row, deps.now)?;
                if last && r.complete {
                    c.execute(
                        "DELETE FROM state WHERE key = ?1",
                        [format!("pending:{}", r.path)],
                    )?;
                }
                Ok(())
            })?;
            summary.blocks += 1;
        }
    }
    drop(backend);
    Ok(())
}

/// Orden de una corrida: `(índice del historial, bloques a tomar)`. `shape` trae, por historial,
/// su fecha y cuántos bloques listos tiene. Los recientes (`RECENT`), del más nuevo, usan hasta
/// tres cuartos del cupo; los atrasados, del más viejo, tienen reservado el resto; lo que un
/// grupo no usa pasa al otro.
fn plan(shape: &[(u64, usize)], now: u64, max_blocks: usize) -> Vec<(usize, usize)> {
    let (mut recent, mut backlog): (Vec<usize>, Vec<usize>) =
        (0..shape.len()).partition(|&i| now.saturating_sub(shape[i].0) < RECENT);
    recent.sort_by_key(|&i| std::cmp::Reverse(shape[i].0));
    backlog.sort_by_key(|&i| shape[i].0);
    let total = |group: &[usize]| group.iter().map(|&i| shape[i].1).sum::<usize>();
    let reserve = (max_blocks / 4).max(1).min(max_blocks);
    let recent_first = total(&recent).min(max_blocks - reserve);
    let backlog_quota = total(&backlog).min(max_blocks - recent_first);
    let recent_extra = max_blocks - recent_first - backlog_quota;

    let mut left: Vec<usize> = shape.iter().map(|s| s.1).collect();
    let mut out = Vec::new();
    take(&recent, recent_first, &mut left, &mut out);
    take(&backlog, backlog_quota, &mut left, &mut out);
    take(&recent, recent_extra, &mut left, &mut out);
    out
}

/// Toma hasta `n` bloques de `group`, en su orden, de lo que le queda a cada historial.
fn take(group: &[usize], mut n: usize, left: &mut [usize], out: &mut Vec<(usize, usize)>) {
    for &i in group {
        if n == 0 {
            return;
        }
        let k = left[i].min(n);
        if k > 0 {
            out.push((i, k));
            left[i] -= k;
            n -= k;
        }
    }
}

/// Pasa al siguiente escalón de la calibración que levante: lo guarda en `[sessions] args`, lo
/// anota en el estado y devuelve el servidor nuevo. `None` si los flags no son de la escalera
/// (los eligió la persona: no se tocan) o ya no hay escalón más bajo.
fn step_down(
    dir: &Path,
    cfg: &mut Sessions,
    deps: &Deps,
    store: &mut Store,
) -> Result<Option<Backend>> {
    while let Some(lower) = super::calibrate::below(&cfg.args) {
        cfg.args = lower;
        (deps.save_args)(&cfg.args)?;
        let note = serde_json::json!({"args": cfg.args, "at": deps.now}).to_string();
        store.write(|c| store::set_state(c, "stepped_down", &note))?;
        if let Ok(backend) = (deps.start)(cfg, dir) {
            return Ok(Some(backend));
        }
    }
    Ok(None)
}

/// Guarda un bloque entero en una transacción: sus notas, los mensajes vistos y el offset.
fn save_block(
    c: &rusqlite::Connection,
    r: &Ready,
    block: &Block,
    notes: Vec<topics::NewNote>,
    row: SourceRow,
    now: u64,
) -> Result<()> {
    let clock = store::clock(c, r.project)?;
    for note in notes {
        let session = note.session.clone();
        let saved = topics::save(c, r.project, note, topics::JOIN)?;
        let shown = topics::last_retrieved(c, saved.topic)?;
        if shown.is_some_and(|at| now.saturating_sub(at) <= USED_WINDOW) {
            topics::record(c, saved.topic, Event::Used, &session, clock, now)?;
        }
    }
    for m in &block.messages {
        store::mark_seen(c, &r.path, m.hash())?;
    }
    store::tick(c, r.project)?;
    store::set_source(c, &r.path, row)
}

/// Una línea de `sessions-events.jsonl`: `recall` mostró un tema.
#[derive(Debug, Serialize, Deserialize)]
pub struct Shown {
    pub topic: i64,
    pub session: String,
    pub at: u64,
}

/// Suma a la base lo que mostró `recall` desde la corrida anterior.
fn integrate_events(dir: &Path, store: &mut Store) -> Result<()> {
    let path = dir.join(EVENTS);
    let taken = dir.join(format!("{EVENTS}.taking"));
    if std::fs::rename(&path, &taken).is_err() {
        return Ok(());
    }
    let text = std::fs::read_to_string(&taken).unwrap_or_default();
    store.write(|c| {
        for line in text.lines() {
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
                topics::record(c, shown.topic, Event::Retrieved, &shown.session, clock, shown.at)?;
            }
        }
        Ok(())
    })?;
    let _ = std::fs::remove_file(&taken);
    Ok(())
}

// ---- recursos del sistema ----

/// RAM libre en bytes; `None` donde no se sabe medir (macOS).
#[cfg(windows)]
pub fn free_ram() -> Option<u64> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: la estructura es de datos planos; ceros es un valor válido antes de llenarla
    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: `status` está inicializada y su tamaño va en `dwLength`
    (unsafe { GlobalMemoryStatusEx(&mut status) } != 0).then_some(status.ullAvailPhys)
}

#[cfg(target_os = "linux")]
pub fn free_ram() -> Option<u64> {
    let info = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = info.lines().find(|l| l.starts_with("MemAvailable:"))?;
    let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb * 1024)
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn free_ram() -> Option<u64> {
    None
}

/// Porcentaje de batería si la PC está sin cargador; `None` enchufada, sin batería o donde no
/// se sabe (macOS).
#[cfg(windows)]
pub fn battery() -> Option<u8> {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    // SAFETY: la estructura es de datos planos; ceros es un valor válido antes de llenarla
    let mut status: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    // SAFETY: `status` vive mientras dura la llamada
    if unsafe { GetSystemPowerStatus(&mut status) } == 0 {
        return None;
    }
    // ACLineStatus 0 = sin cargador; BatteryLifePercent 255 = desconocido
    (status.ACLineStatus == 0 && status.BatteryLifePercent <= 100)
        .then_some(status.BatteryLifePercent)
}

#[cfg(target_os = "linux")]
pub fn battery() -> Option<u8> {
    let dir = std::fs::read_dir("/sys/class/power_supply").ok()?;
    for entry in dir.filter_map(Result::ok) {
        let read = |f: &str| std::fs::read_to_string(entry.path().join(f)).ok();
        if read("type").is_some_and(|t| t.trim() == "Battery")
            && read("status").is_some_and(|s| s.trim() == "Discharging")
        {
            return read("capacity")?.trim().parse().ok();
        }
    }
    None
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn battery() -> Option<u8> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::sessions::llm::tests::{completion, fake_server};
    use crate::test_util::TempPath;
    use serde_json::json;

    /// Un historial de Claude Code de un proyecto en `tmp/repo`.
    fn history(tmp: &Path) -> PathBuf {
        let repo = tmp.join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        let dir = tmp
            .join("home")
            .join(".claude")
            .join("projects")
            .join("repo");
        std::fs::create_dir_all(&dir).unwrap();
        let cwd = repo.to_string_lossy().to_string();
        let lines = [
            json!({"type":"user","cwd":cwd,"timestamp":"2026-12-05T10:00:00Z",
                "message":{"content":"¿SQLite o Postgres? mi clave es sk-abcdefghijklmnop1234"}}),
            json!({"type":"assistant","message":{"content":[{"type":"text","text":"Propongo SQLite."}]}}),
            json!({"type":"user","timestamp":"2026-12-05T10:01:00Z","message":{"content":"Dale, SQLite."}}),
        ];
        let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
        let path = dir.join("sess1.jsonl");
        std::fs::write(&path, text).unwrap();
        path
    }

    /// Configuración activa con un servidor y un modelo que existen (archivos vacíos).
    fn config(tmp: &Path) -> Sessions {
        let server = tmp.join("llama-server");
        let model = tmp.join("model.gguf");
        std::fs::write(&server, "").unwrap();
        std::fs::write(&model, "").unwrap();
        Sessions {
            enabled: true,
            server: Some(server),
            model: Some(model),
            ..Sessions::default()
        }
    }

    fn deps<'a>(
        home: &'a Path,
        start: &'a dyn Fn(&Sessions, &Path) -> Result<Backend>,
    ) -> Deps<'a> {
        Deps {
            home,
            env: &|_| None,
            embed: &|_, _| None,
            start,
            save_args: &|_| panic!("no tenía que cambiar los flags"),
            // una hora después: la sesión de prueba ya está quieta
            now: crate::walk::unix_now() + 3600,
            free_ram: None,
            battery: None,
        }
    }

    fn never(_: &Sessions, _: &Path) -> Result<Backend> {
        panic!("no tenía que levantar el modelo")
    }

    #[test]
    fn off_and_missing_files_do_not_start_anything() {
        let tmp = TempPath::new("sess-run-off");
        let home = tmp.join("home");
        let dir = tmp.join("memory");
        let off = run(&dir, &Sessions::default(), &deps(&home, &never)).unwrap();
        assert_eq!(off.status, "off");
        let mut cfg = config(&tmp);
        cfg.model = Some(tmp.join("falta.gguf"));
        let disabled = run(&dir, &cfg, &deps(&home, &never)).unwrap();
        assert_eq!(disabled.status, "disabled");
        assert_eq!(disabled.reason.as_deref(), Some("model not found"));
        let store = Store::open(&dir.join(DB)).unwrap();
        assert_eq!(last(&store).unwrap().status, "disabled");
    }

    #[test]
    fn a_quiet_session_is_processed_once_and_then_there_is_nothing_new() {
        let tmp = TempPath::new("sess-run-e2e");
        history(&tmp);
        let home = tmp.join("home");
        let dir = tmp.join("memory");
        let cfg = config(&tmp);
        let reply = "# Base\n- Se eligió `SQLite`; `Postgres` quedó descartado.\nTags: sqlite";
        let (base, seen) = fake_server(vec![completion(reply)]);
        let start = move |_: &Sessions, _: &Path| -> Result<Backend> {
            Ok(Backend {
                base: base.clone(),
                server: None,
            })
        };
        let first = run(&dir, &cfg, &deps(&home, &start)).unwrap();
        assert_eq!(first.status, "done");
        assert_eq!(
            (first.blocks, first.notes, first.failed, first.pending),
            (1, 1, 0, 0)
        );
        let sent = seen.lock().unwrap()[0].clone();
        assert!(sent.contains("[secret]") && !sent.contains("sk-abcdef"));
        let store = Store::open(&dir.join(DB)).unwrap();
        let topic: i64 = store
            .conn()
            .query_row("SELECT id FROM topics", [], |r| r.get(0))
            .unwrap();
        assert_eq!(
            topics::current_lines(store.conn(), topic).unwrap(),
            vec!["Se eligió `SQLite`; `Postgres` quedó descartado."]
        );
        drop(store);
        // sin cambios en el historial: no levanta el modelo
        let second = run(&dir, &cfg, &deps(&home, &never)).unwrap();
        assert_eq!(second.status, "idle");
    }

    #[test]
    fn a_session_still_being_written_waits() {
        let tmp = TempPath::new("sess-run-wait");
        history(&tmp);
        let home = tmp.join("home");
        let mut d = deps(&home, &never);
        d.now = crate::walk::unix_now();
        let summary = run(&tmp.join("memory"), &config(&tmp), &d).unwrap();
        assert_eq!(summary.status, "idle");
    }

    #[test]
    fn low_battery_skips_and_keeps_the_blocks_pending() {
        let tmp = TempPath::new("sess-run-battery");
        history(&tmp);
        let home = tmp.join("home");
        let mut d = deps(&home, &never);
        d.battery = Some(12);
        let summary = run(&tmp.join("memory"), &config(&tmp), &d).unwrap();
        assert_eq!(summary.status, "skipped");
        assert_eq!(summary.reason.as_deref(), Some("low battery"));
        assert_eq!(summary.pending, 1);
    }

    #[test]
    fn a_failed_block_does_not_advance_and_is_retried_later() {
        let tmp = TempPath::new("sess-run-fail");
        history(&tmp);
        let home = tmp.join("home");
        let dir = tmp.join("memory");
        let cfg = config(&tmp);
        // un servidor que no responde nada
        let start = |_: &Sessions, _: &Path| -> Result<Backend> {
            Ok(Backend {
                base: "http://127.0.0.1:9".into(),
                server: None,
            })
        };
        let failed = run(&dir, &cfg, &deps(&home, &start)).unwrap();
        assert_eq!((failed.blocks, failed.failed), (0, 1));
        let (base, _) = fake_server(vec![completion("nothing")]);
        let ok = move |_: &Sessions, _: &Path| -> Result<Backend> {
            Ok(Backend {
                base: base.clone(),
                server: None,
            })
        };
        let retried = run(&dir, &cfg, &deps(&home, &ok)).unwrap();
        assert_eq!((retried.blocks, retried.notes), (1, 0));
    }

    #[test]
    fn a_crashed_server_steps_down_saves_the_flags_and_retries_the_block() {
        use super::super::calibrate::LADDER;
        use std::sync::Mutex;
        let owned = |r: &[&str]| r.iter().map(|a| a.to_string()).collect::<Vec<_>>();
        let tmp = TempPath::new("sess-run-step");
        history(&tmp);
        let home = tmp.join("home");
        let dir = tmp.join("memory");
        let mut cfg = config(&tmp);
        cfg.args = owned(LADDER[0]);
        let (alive, _) = fake_server(vec![completion("nothing")]);
        // con `-ub 256` el servidor se cae (nadie escucha); con `-ub 128` responde
        let started = Mutex::new(Vec::new());
        let start = |c: &Sessions, _: &Path| -> Result<Backend> {
            started.lock().unwrap().push(c.args.clone());
            let base = if c.args == owned(LADDER[0]) {
                "http://127.0.0.1:9".to_string()
            } else {
                alive.clone()
            };
            Ok(Backend { base, server: None })
        };
        let saved = Mutex::new(Vec::new());
        let save = |a: &[String]| -> Result<()> {
            saved.lock().unwrap().push(a.to_vec());
            Ok(())
        };
        let mut d = deps(&home, &start);
        d.save_args = &save;
        let summary = run(&dir, &cfg, &d).unwrap();
        assert_eq!((summary.blocks, summary.failed), (1, 0));
        assert_eq!(summary.stepped_down, Some(owned(LADDER[1])));
        assert_eq!(*saved.lock().unwrap(), vec![owned(LADDER[1])]);
        assert_eq!(
            *started.lock().unwrap(),
            vec![owned(LADDER[0]), owned(LADDER[1])]
        );
        let store = Store::open(&dir.join(DB)).unwrap();
        let note = store::state(store.conn(), "stepped_down").unwrap().unwrap();
        assert!(note.contains("\"128\""), "{note}");
    }

    #[test]
    fn on_the_last_rung_a_crash_leaves_the_block_for_later() {
        use super::super::calibrate::LADDER;
        let tmp = TempPath::new("sess-run-last-rung");
        history(&tmp);
        let home = tmp.join("home");
        let mut cfg = config(&tmp);
        cfg.args = LADDER[3].iter().map(|a| a.to_string()).collect();
        let start = |_: &Sessions, _: &Path| -> Result<Backend> {
            Ok(Backend {
                base: "http://127.0.0.1:9".into(),
                server: None,
            })
        };
        let summary = run(&tmp.join("memory"), &cfg, &deps(&home, &start)).unwrap();
        assert_eq!((summary.blocks, summary.failed, summary.pending), (0, 1, 0));
        assert_eq!(summary.stepped_down, None);
    }

    /// Plan con `recent` historiales recientes y `old` atrasados, cada uno con `blocks` bloques.
    /// Los recientes van de `now` hacia atrás y los atrasados desde hace 10 días.
    fn plan_of(recent: &[usize], old: &[usize], max: usize) -> (Vec<(usize, usize)>, usize) {
        let now = 1_000_000_000;
        let mut shape: Vec<(u64, usize)> = recent
            .iter()
            .enumerate()
            .map(|(k, &b)| (now - k as u64 * 60, b))
            .collect();
        shape.extend(
            old.iter()
                .enumerate()
                .map(|(k, &b)| (now - 10 * 86_400 - k as u64 * 60, b)),
        );
        (plan(&shape, now, max), recent.len())
    }

    /// Bloques del plan que van a recientes y a atrasados.
    fn split(order: &[(usize, usize)], recents: usize) -> (usize, usize) {
        order.iter().fold(
            (0, 0),
            |(r, o), &(i, k)| {
                if i < recents { (r + k, o) } else { (r, o + k) }
            },
        )
    }

    #[test]
    fn recent_first_with_a_reserve_for_the_backlog() {
        let (order, n) = plan_of(&[10, 10, 10], &[10, 10, 10], 20);
        assert_eq!(split(&order, n), (15, 5));
        // recientes del más nuevo (índice 0); atrasados del más viejo (el último)
        assert_eq!(order[0], (0, 10));
        assert_eq!(order.last(), Some(&(5, 5)));
    }

    #[test]
    fn a_group_alone_or_short_leaves_its_quota_to_the_other() {
        assert_eq!(split(&plan_of(&[40], &[], 20).0, 1), (20, 0));
        let (only_old, _) = plan_of(&[], &[20, 20], 20);
        assert_eq!(only_old, vec![(1, 20)]);
        assert_eq!(split(&plan_of(&[3], &[40], 20).0, 1), (3, 17));
        let (order, n) = plan_of(&[30], &[2], 20);
        assert_eq!(split(&order, n), (18, 2));
        // el reciente vuelve al final y sigue donde quedó
        assert_eq!(order, vec![(0, 15), (1, 2), (0, 3)]);
    }

    #[test]
    fn with_a_single_block_the_backlog_goes_first() {
        assert_eq!(plan_of(&[5], &[5], 1).0, vec![(1, 1)]);
        assert_eq!(plan_of(&[5], &[], 1).0, vec![(0, 1)]);
    }

    #[test]
    fn an_old_history_gets_its_reserved_block_in_the_first_run() {
        let tmp = TempPath::new("sess-run-order");
        let recent = history(&tmp);
        let old = recent.with_file_name("viejo.jsonl");
        std::fs::copy(&recent, &old).unwrap();
        let ten_days = std::time::SystemTime::now() - Duration::from_secs(10 * 86_400);
        std::fs::File::options()
            .write(true)
            .open(&old)
            .unwrap()
            .set_modified(ten_days)
            .unwrap();
        let home = tmp.join("home");
        let dir = tmp.join("memory");
        let mut cfg = config(&tmp);
        cfg.max_blocks = 1;
        let (base, _) = fake_server(vec![completion("nothing")]);
        let start = move |_: &Sessions, _: &Path| -> Result<Backend> {
            Ok(Backend {
                base: base.clone(),
                server: None,
            })
        };
        let summary = run(&dir, &cfg, &deps(&home, &start)).unwrap();
        assert_eq!((summary.blocks, summary.pending), (1, 1));
        let store = Store::open(&dir.join(DB)).unwrap();
        let done: String = store
            .conn()
            .query_row("SELECT path FROM sources WHERE size > 0", [], |r| r.get(0))
            .unwrap();
        assert!(done.ends_with("viejo.jsonl"), "{done}");
    }

    #[test]
    fn what_recall_showed_becomes_an_event() {
        let tmp = TempPath::new("sess-run-events");
        let dir = tmp.join("memory");
        let topic = {
            let mut store = Store::open(&dir.join(DB)).unwrap();
            store
                .write(|c| {
                    let p = store::project_id(c, "/r", true)?.unwrap();
                    c.execute(
                        "INSERT INTO topics(project, title, tags, updated) VALUES(?1, 'T', '[]', '')",
                        [p],
                    )?;
                    Ok(c.last_insert_rowid())
                })
                .unwrap()
        };
        let line = serde_json::to_string(&Shown {
            topic,
            session: "s9".into(),
            at: 50,
        })
        .unwrap();
        std::fs::write(dir.join(EVENTS), format!("{line}\nbasura\n")).unwrap();
        let home = tmp.join("home");
        run(&dir, &config(&tmp), &deps(&home, &never)).unwrap();
        let store = Store::open(&dir.join(DB)).unwrap();
        assert_eq!(
            topics::last_retrieved(store.conn(), topic).unwrap(),
            Some(50)
        );
        assert!(!dir.join(EVENTS).exists());
    }
}
