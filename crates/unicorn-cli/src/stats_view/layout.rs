//! Arma la ventana: cabecera; a la izquierda las secciones y los links de donación; a la
//! derecha la mascota y la frase. Nunca se corta texto: si la mascota no entra a la derecha va
//! arriba, y si tampoco entra, no se muestra.
use super::pet::{self, Frame, SPRITE_WIDTH};
use super::term::Term;
use super::text::{DONATIONS, width, wrap};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Style {
    Header,
    Title,
    Metric,
    Note,
}

#[derive(Clone, Debug)]
pub(super) struct Line {
    pub(super) text: String,
    pub(super) style: Style,
}

pub(super) fn line(style: Style, text: impl Into<String>) -> Line {
    Line {
        text: text.into(),
        style,
    }
}

/// Lo que se muestra, sin los links de donación (los agrega [`layout`]).
pub(super) struct Window {
    pub(super) head: Vec<Line>,
    pub(super) body: Vec<Line>,
}

impl Window {
    #[cfg(test)]
    pub(super) fn texts(&self) -> impl Iterator<Item = &str> {
        self.head.iter().chain(&self.body).map(|l| l.text.as_str())
    }
}

const ACCENT: (u8, u8, u8) = (46, 184, 158);
/// Columnas entre el texto y la mascota.
const GAP: usize = 4;
/// Ancho de la columna derecha (mascota y frase).
pub(super) const RIGHT_WIDTH: usize = SPRITE_WIDTH + 2;

fn paint(l: &Line, term: Term) -> String {
    if !term.color || l.text.is_empty() {
        return l.text.clone();
    }
    let (r, g, b) = ACCENT;
    let accent = if term.truecolor {
        format!("\x1b[38;2;{r};{g};{b}m")
    } else {
        "\x1b[36m".to_owned()
    };
    match l.style {
        Style::Header | Style::Title => format!("\x1b[1m{accent}{}\x1b[0m", l.text),
        Style::Metric => l.text.clone(),
        Style::Note => format!("\x1b[90m{}\x1b[0m", l.text),
    }
}

/// Las líneas listas para imprimir con el cuadro `frame` de la mascota.
pub(super) fn layout(window: &Window, phrase: &str, term: Term, frame: Frame) -> Vec<String> {
    let mut left = window.body.clone();
    left.push(line(Style::Metric, ""));
    left.extend(DONATIONS.iter().map(|d| line(Style::Metric, *d)));
    let paint_all = |lines: &[Line]| lines.iter().map(|l| paint(l, term)).collect::<Vec<_>>();
    let mut out = paint_all(&window.head);
    if !term.truecolor {
        out.extend(paint_all(&left));
        return out;
    }
    let mut right = pet::sprite_lines(frame);
    right.push(String::new());
    right.extend(
        wrap(phrase, RIGHT_WIDTH)
            .into_iter()
            .map(|p| paint(&line(Style::Note, p), term)),
    );
    // a la derecha, centrado respecto de las secciones; solo cuentan las filas que comparten
    // línea con el unicornio (los links de abajo pueden ser más largos)
    let top = window.body.len().saturating_sub(right.len()) / 2;
    let shared = top..top + right.len();
    let left_width = left[shared.start.min(left.len())..shared.end.min(left.len())]
        .iter()
        .map(|l| width(&l.text))
        .max()
        .unwrap_or(0);
    if left_width + GAP + RIGHT_WIDTH <= term.width {
        for i in 0..left.len().max(shared.end) {
            let l = left.get(i);
            let text = l.map_or(String::new(), |l| paint(l, term));
            match i.checked_sub(top).and_then(|j| right.get(j)) {
                Some(r) => {
                    let pad = left_width - l.map_or(0, |l| width(&l.text));
                    out.push(format!("{text}{}{r}", " ".repeat(pad + GAP)));
                }
                None => out.push(text),
            }
        }
    } else if term.width >= RIGHT_WIDTH {
        // arriba, como cabecera
        out.push(String::new());
        out.extend(right);
        out.extend(paint_all(&left));
    } else {
        out.extend(paint_all(&left));
    }
    out
}
