//! Salida adaptativa por etapas, con un mensaje corto al inicio de cada una:
//! `-- high relevance` (lo mejor con contenido), `-- low relevance` (el resto en el formato de
//! la herramienta), y al final lo omitido, lo que quedó afuera por tope y, si corresponde,
//! `TRY`/`STOP`.
//!
//! Toda decisión de tamaño pasa por [`crate::budget`]: techos proporcionales para búsquedas y
//! listados filtrados, techo indicativo [`take_lines`] para documentos y volcados sin filtro,
//! y la invariante universal [`keep_if_smaller`] («nunca más pesado que el original»).
mod content;
mod footer;
mod paths;
mod rows;
mod search;
#[cfg(test)]
mod tests;

pub use content::{content_plain, content_words, direct};
pub use footer::{already_shown, error, omitted_line, stop_line, strikes_foot};
pub use paths::paths;
pub use search::{Annex, LinesPage, lines};

use super::analyze::Intent;
use super::found::Output;
use super::strikes::Tally;
use crate::config::Output as Limits;
use crate::tokens::chars_for;

/// Caracteres de una línea mostrada.
const LINE_CHARS: usize = 200;
/// Tokens reservados para el pie (avisos, omitidos, `-- N more`, `TRY`/`STOP`).
const FOOTER_TOKENS: usize = 70;

/// Lo que queda para el cuerpo de una página de `total_tokens`.
fn body_tokens(total_tokens: usize) -> usize {
    total_tokens.saturating_sub(FOOTER_TOKENS).max(1)
}

/// Página en construcción con su presupuesto de cuerpo.
struct Page {
    body: String,
    /// Caracteres de `body`: se suman al escribir, así `fits` no recuenta todo el cuerpo.
    body_chars: usize,
    foot: Vec<String>,
    total_chars: usize,
}

impl Page {
    fn with_budget(total_tokens: usize) -> Self {
        // un total más chico que el pie se usa entero: no hay de dónde reservar
        let body = if total_tokens > FOOTER_TOKENS {
            body_tokens(total_tokens)
        } else {
            total_tokens
        };
        Page {
            body: String::new(),
            body_chars: 0,
            foot: vec![],
            total_chars: chars_for(body),
        }
    }

    fn fits(&self, extra: &str) -> bool {
        self.body_chars + extra.chars().count() <= self.total_chars
    }

    fn set_body(&mut self, body: String) {
        self.body_chars = body.chars().count();
        self.body = body;
    }

    fn push(&mut self, text: &str) {
        self.body_chars += text.chars().count();
        self.body.push_str(text);
    }
    fn finish(self) -> String {
        let mut s = self.body;
        for f in self.foot {
            s.push_str(&f);
            s.push('\n');
        }
        s
    }
}

/// Quién arma la página y, con eso, cómo se acota.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Policy {
    /// Respuesta de Unicorn: techos según el tamaño original y, sin señal de relevancia, solo
    /// reordenar. Los extractos nunca pesan más que la salida de la herramienta.
    Answer,
    /// `post-tool`: achicar al techo que ya calculó quien llama, que compara contra stdout.
    Reduce(usize),
}

/// Lo que comparten las páginas de resultados.
pub struct Request<'a> {
    pub out: &'a Output,
    pub intent: &'a Intent,
    pub limits: &'a Limits,
    pub max_lines: usize,
    pub tally: &'a Tally,
    pub policy: Policy,
}
