//! El modelo durante una corrida: levanta `llama-server` una vez y extrae bloques; si se cae,
//! baja un escalón de la calibración y reintenta, sin que quien lo usa vea el cambio.
use std::path::Path;
use std::time::Duration;

use anyhow::Result;

use super::block::Block;
use super::calibrate;
use super::llm::Chat;
use super::pipeline::{self, Extracted, Origin};
use super::run::Deps;
use super::server::{Launch, Server};
use super::store::{self, Store};
use super::trace::{self, Event};
use crate::config::Sessions;

/// Contexto de `llama-server`: un bloque acortado y la respuesta entran con holgura.
const CONTEXT: usize = 16_384;

/// El modelo levantado.
pub struct Backend {
    pub base: String,
    pub server: Option<Server>,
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
    let launch = Launch {
        binary: cfg.server.clone().unwrap_or_default(),
        model: cfg.model.clone().unwrap_or_default(),
        context: CONTEXT,
        threads: None,
        extra: cfg.args.clone(),
        log: dir.join("llama-server.log"),
    };
    let server = Server::start(&launch)?;
    Ok(Backend {
        base: server.base.clone(),
        server: Some(server),
    })
}

/// El modelo de una corrida.
pub(super) struct Model<'r, 'd> {
    pub dir: &'r Path,
    pub deps: &'r Deps<'d>,
    /// La configuración con los flags vigentes (cambian al bajar de escalón).
    pub cfg: Sessions,
    backend: Backend,
    /// Lo que tardó en levantarse, sumando los escalones.
    pub load: Duration,
    /// Los flags del escalón al que bajó, si bajó.
    pub stepped_down: Option<Vec<String>>,
}

impl<'r, 'd> Model<'r, 'd> {
    pub fn start(dir: &'r Path, cfg: &Sessions, deps: &'r Deps<'d>) -> Result<Self> {
        let (backend, load) = launch(dir, cfg, deps)?;
        Ok(Model {
            dir,
            deps,
            cfg: cfg.clone(),
            backend,
            load,
            stepped_down: None,
        })
    }

    /// Lo que sale de `block`; `None` si `llama-server` se cayó y no hay escalón más bajo.
    pub fn extract(
        &mut self,
        block: &Block,
        origin: &Origin,
        store: &mut Store,
    ) -> Result<Option<Extracted>> {
        loop {
            let chat = Chat::new(
                &self.backend.base,
                "local",
                pipeline::MAX_TOKENS,
                pipeline::TIMEOUT,
            );
            let extracted = pipeline::extract_block(block, origin, &chat, self.deps.embed, true);
            if extracted.error.is_none() || !self.backend.crashed() {
                return Ok(Some(extracted));
            }
            if !self.step_down(store)? {
                return Ok(None);
            }
        }
    }

    /// Pasa al siguiente escalón de la calibración que levante: lo guarda en `[sessions] args`
    /// y lo anota en el estado. `false` si los flags no son de la escalera (los eligió la
    /// persona: no se tocan) o ya no hay escalón más bajo.
    fn step_down(&mut self, store: &mut Store) -> Result<bool> {
        while let Some(lower) = calibrate::below(&self.cfg.args) {
            self.cfg.args = lower;
            (self.deps.save_args)(&self.cfg.args)?;
            let note = serde_json::json!({"args": self.cfg.args, "at": self.deps.now()});
            store.write(|c| store::set_state(c, "stepped_down", &note.to_string()))?;
            // el proceso caído ya no tiene nada que cerrar: se reemplaza por el del escalón
            if let Ok((backend, load)) = launch(self.dir, &self.cfg, self.deps) {
                self.backend = backend;
                self.load += load;
                self.stepped_down = Some(self.cfg.args.clone());
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// Lo que devuelve `f` y cuánto tardó según `clock`.
pub(super) fn timed<T>(clock: &dyn Fn() -> Duration, f: impl FnOnce() -> T) -> (T, Duration) {
    let started = clock();
    let out = f();
    (out, clock().saturating_sub(started))
}

/// Levanta `llama-server` con los flags de `cfg`; devuelve también lo que tardó.
fn launch(dir: &Path, cfg: &Sessions, deps: &Deps) -> Result<(Backend, Duration)> {
    let (backend, load) = timed(deps.clock, || (deps.start)(cfg, dir));
    let backend = backend?;
    trace::trace(
        dir,
        Event::Loaded {
            ms: load.as_millis() as u64,
            args: &cfg.args,
        },
    );
    Ok((backend, load))
}
