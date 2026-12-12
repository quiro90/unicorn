//! Quién atiende un bloque: los proveedores cloud, si la persona los activó, y el modelo local
//! cuando ninguno pudo. `llama-server` se levanta recién con el primer bloque que lo necesita y
//! queda hasta el final de la corrida: recargarlo cuesta más que conservarlo.
use std::path::Path;
use std::time::Duration;

use anyhow::Result;

use super::block::Block;
use super::model::Model;
use super::pipeline::{self, Origin};
use super::run::Deps;
use super::store::Store;
use super::topics::NewNote;
use crate::config::Sessions;
use crate::system::Power;

/// Margen de RAM libre por encima del tamaño del modelo.
const RAM_MARGIN: u64 = 1 << 30;
/// Batería desde la que no se levanta el modelo (sin cargador).
const LOW_BATTERY: u8 = 30;
/// Nombre del modelo local en el resumen de la corrida.
pub const LOCAL: &str = "local";

/// Lo que pasó con un bloque.
pub(super) enum Served {
    /// Las notas y quién respondió.
    Notes(Vec<NewNote>, &'static str),
    /// El pedido falló.
    Failed,
    /// `llama-server` se cayó y no hay escalón más bajo.
    Down,
    /// Ningún cloud pudo y el modelo local no se puede levantar ahora: nadie intentó el bloque.
    NoLocal(String),
}

pub(super) struct Engine<'r, 'd> {
    dir: &'r Path,
    pub deps: &'r Deps<'d>,
    pub cfg: &'r Sessions,
    /// El modelo local, si ya hizo falta.
    model: Option<Model<'r, 'd>>,
}

impl<'r, 'd> Engine<'r, 'd> {
    pub fn new(dir: &'r Path, cfg: &'r Sessions, deps: &'r Deps<'d>) -> Self {
        Self {
            dir,
            deps,
            cfg,
            model: None,
        }
    }

    /// Lo que tardó en levantarse el modelo local hasta ahora.
    pub fn load(&self) -> Duration {
        self.model.as_ref().map_or(Duration::ZERO, |m| m.load)
    }

    /// Los flags del escalón al que bajó el modelo local, si bajó.
    pub fn stepped_down(&self) -> Option<Vec<String>> {
        self.model.as_ref()?.stepped_down.clone()
    }

    pub fn extract(&mut self, block: &Block, origin: &Origin, store: &mut Store) -> Result<Served> {
        let embed = self.deps.embed;
        let cloud = self.deps.cloud;
        // sin cloud no vale la pena preparar un bloque que nadie va a poder leer
        if cloud.is_none()
            && let Err(reason) = self.local()
        {
            return Ok(Served::NoLocal(reason));
        }
        let prepared = pipeline::prepare(block, embed, true);
        let notes = |reply: &str, input: &str| pipeline::finish(reply, input, block, origin, embed);
        if let Some(reply) = cloud.and_then(|ask| ask(&prepared.prompt, &prepared.input)) {
            return Ok(Served::Notes(
                notes(&reply.text, &prepared.input),
                reply.provider,
            ));
        }
        let model = match self.local() {
            Ok(model) => model,
            Err(reason) => return Ok(Served::NoLocal(reason)),
        };
        Ok(match model.ask(&prepared, store)? {
            None => Served::Down,
            Some(e) if e.error.is_some() => Served::Failed,
            Some(e) => Served::Notes(notes(&e.reply, &e.input), LOCAL),
        })
    }

    /// El modelo local, que se levanta la primera vez; si no se puede, por qué.
    fn local(&mut self) -> Result<&mut Model<'r, 'd>, String> {
        let model = match self.model.take() {
            Some(model) => model,
            None => {
                if let Some(reason) = self.no_resources() {
                    return Err(reason);
                }
                Model::start(self.dir, self.cfg, self.deps)
                    .map_err(|e| format!("llama-server did not start: {e:#}"))?
            }
        };
        Ok(self.model.insert(model))
    }

    /// Por qué no conviene levantar el modelo local ahora; `None` si se puede.
    fn no_resources(&self) -> Option<String> {
        if matches!((self.deps.signals)().power, Power::Battery(b) if b < LOW_BATTERY) {
            return Some("low battery".into());
        }
        let size = self
            .cfg
            .model
            .as_deref()
            .and_then(|m| std::fs::metadata(m).ok())
            .map_or(0, |m| m.len());
        (self.deps.free_ram)()
            .is_some_and(|free| free < size + RAM_MARGIN)
            .then(|| "not enough free RAM".into())
    }
}
