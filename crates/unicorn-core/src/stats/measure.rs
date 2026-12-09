//! Lo que se anota durante una consulta.
//!
//! `measure` abre una anotación por hilo mientras corre la consulta y la cierra al terminar.
//! Adentro, los strikes leen la huella (`current_fingerprint`), las páginas de `run/page.rs`
//! anotan lo que mostraron (`note_page`) y quien tiene la salida entera anota su crudo
//! (`note_raw`). Se anota en vez de devolverlo porque el texto pasa por `run_in`, `local` y `web`
//! antes de llegar acá, y devolverlo cambiaría todas esas firmas solo para las estadísticas.
//! Fuera de `measure`, anotar no hace nada (así la salida de un comando ya corrido no se cuenta
//! como consulta).
use std::cell::RefCell;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use super::Sample;
use super::usage::Kind;

#[derive(Debug, Default)]
struct Call {
    fingerprint: Vec<u32>,
    files: usize,
    parts: usize,
    raw: Option<(Kind, usize)>,
    shown: Vec<String>,
    suggested: Vec<String>,
}

thread_local! {
    static CALL: RefCell<Option<Call>> = const { RefCell::new(None) };
}

/// Aciertos y fallos de caché de todo el proceso; cada consulta toma la diferencia.
static CACHE_HIT: AtomicU64 = AtomicU64::new(0);
static CACHE_MISS: AtomicU64 = AtomicU64::new(0);

/// Anota aciertos y fallos de una caché (vectores o fuentes web).
pub fn note_cache(hit: usize, miss: usize) {
    CACHE_HIT.fetch_add(hit as u64, Ordering::Relaxed);
    CACHE_MISS.fetch_add(miss as u64, Ordering::Relaxed);
}

fn cache_counts() -> (u64, u64) {
    (
        CACHE_HIT.load(Ordering::Relaxed),
        CACHE_MISS.load(Ordering::Relaxed),
    )
}

/// Cambia la anotación en curso, si hay una.
fn with_call(change: impl FnOnce(&mut Call)) {
    CALL.with(|c| {
        if let Some(call) = c.borrow_mut().as_mut() {
            change(call);
        }
    });
}

/// Lo que mostró una página: archivos y fragmentos de la etapa alta. La última anotación gana.
pub(crate) fn note_page(files: usize, parts: usize) {
    with_call(|call| {
        call.files = files;
        call.parts = parts;
    });
}

/// El tipo de la consulta y los caracteres que habría dado sin recortar. La última gana.
pub(crate) fn note_raw(kind: Kind, chars: usize) {
    with_call(|call| call.raw = Some((kind, chars)));
}

/// Archivos que mostró una búsqueda y los que sugirió la memoria (para la memoria de archivos).
pub(crate) fn note_memory(shown: Vec<String>, suggested: Vec<String>) {
    with_call(|call| {
        call.shown = shown;
        call.suggested = suggested;
    });
}

/// Huella de la consulta en curso (para los strikes); vacía fuera de una consulta.
pub(crate) fn current_fingerprint() -> Vec<u32> {
    CALL.with(|c| {
        c.borrow()
            .as_ref()
            .map(|call| call.fingerprint.clone())
            .unwrap_or_default()
    })
}

/// Mide una consulta: `f` corre con la huella anotada y devuelve el texto; el resultado trae
/// lo medido (sin escribir nada). Sin crudo anotado, la consulta es [`Kind::Other`] y su crudo
/// es lo entregado: no suma ahorro.
pub(crate) fn measure<T>(
    cwd: &Path,
    fingerprint: Vec<u32>,
    text_of: impl Fn(&T) -> usize,
    f: impl FnOnce() -> anyhow::Result<T>,
) -> anyhow::Result<(T, Sample)> {
    let started = std::time::Instant::now();
    let cache_before = cache_counts();
    let previous = CALL.with(|c| {
        c.borrow_mut().replace(Call {
            fingerprint: fingerprint.clone(),
            ..Call::default()
        })
    });
    let result = f();
    let call = CALL.with(|c| std::mem::replace(&mut *c.borrow_mut(), previous));
    let out = result?;
    let ms = started.elapsed().as_millis() as u64;
    let call = call.unwrap_or_default();
    let cache_after = cache_counts();
    let chars_out = text_of(&out);
    let (kind, raw_chars) = call.raw.unwrap_or((Kind::Other, chars_out));
    let sample = Sample {
        root: super::project_root(cwd),
        ms,
        files: call.files,
        parts: call.parts,
        chars_out,
        kind,
        raw_chars,
        fingerprint,
        cache_hit: cache_after.0.saturating_sub(cache_before.0),
        cache_miss: cache_after.1.saturating_sub(cache_before.1),
        shown: call.shown,
        suggested: call.suggested,
        opened: vec![],
    };
    Ok((out, sample))
}
