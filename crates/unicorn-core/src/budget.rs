//! Políticas únicas de presupuesto y tamaño de salida para todo `unicorn-core`.
//!
//! Centraliza tres decisiones que antes estaban duplicadas o acopladas a topes fijos:
//! - [`Proportional`]: techo porcentual sobre el tamaño original, con piso mínimo y techo máximo,
//!   para búsquedas locales, listados y `post-tool`.
//! - [`take_lines`]: techo indicativo que frena en límite de línea, para documentos, `recall` y
//!   volcados sin filtro.
//! - [`keep_if_smaller`]: invariante universal — ninguna salida formateada puede pesar más que
//!   el original crudo que reemplaza.

use crate::config::Output;
use crate::tokens::{chars_for, clip, estimate_tokens};

/// Freno de relevancia: por debajo de esta fracción del mejor puntaje algo ya no responde.
pub const KNEE: f32 = 0.35;

/// `true` si `score` cae por debajo de la fracción `knee` del mejor puntaje. Sin un mejor
/// puntaje positivo no hay con qué comparar y nada queda afuera.
pub fn below_knee(score: f32, best: f32, knee: f32) -> bool {
    best > 0.0 && score < best * knee
}

/// Presupuesto proporcional para búsquedas en dos etapas (alta relevancia + resto).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchBudgets {
    /// Techo de tokens de la etapa de alta relevancia.
    pub high_tokens: usize,
    /// Techo de tokens de la etapa de baja relevancia.
    pub rest_tokens: usize,
    /// Techo total de ambas etapas (`high_tokens + rest_tokens`, nunca mayor a `max_tokens` ni
    /// al tamaño original).
    pub total_tokens: usize,
}

impl SearchBudgets {
    /// Reparte `total_tokens` entre etapa alta y baja según `search_high_percent : search_rest_percent`.
    pub fn split(output: &Output, total_tokens: usize) -> Self {
        let total_pct = search_percent(output);
        let high_tokens = total_tokens
            .saturating_mul(output.search_high_percent)
            .checked_div(total_pct)
            .unwrap_or(0);
        Self {
            high_tokens,
            rest_tokens: total_tokens.saturating_sub(high_tokens),
            total_tokens,
        }
    }
}

/// Parte de la salida original que ocupan las dos etapas juntas.
fn search_percent(output: &Output) -> usize {
    output
        .search_high_percent
        .saturating_add(output.search_rest_percent)
}

/// Cálculo de techos proporcionales sobre el tamaño de la entrada original.
pub struct Proportional;

impl Proportional {
    /// Techo de tokens para una salida filtrada de `raw_tokens`.
    ///
    /// Devuelve `None` si `raw_tokens <= min_tokens` (por debajo del piso no se recorta por
    /// porcentaje; solo se reordena). Por encima del piso, el techo nunca cae por debajo de
    /// `min_tokens` para evitar que una entrada apenas mayor al piso reciba menos espacio que una
    /// menor, y nunca supera `max_tokens` ni `raw_tokens`.
    pub fn ceiling(
        raw_tokens: usize,
        pct: usize,
        min_tokens: usize,
        max_tokens: usize,
    ) -> Option<usize> {
        if raw_tokens <= min_tokens {
            return None;
        }
        let upper = max_tokens.max(min_tokens);
        let scaled = raw_tokens.saturating_mul(pct) / 100;
        Some(scaled.clamp(min_tokens, upper).min(raw_tokens))
    }

    /// Techo proporcional para un listado filtrado (`find`, `ls`, `fd`, `tree`, `post-tool`).
    pub fn list_ceiling(output: &Output, raw_tokens: usize) -> Option<usize> {
        Self::ceiling(
            raw_tokens,
            output.list_percent,
            output.min_tokens,
            output.max_tokens,
        )
    }

    /// Techos proporcionales de dos etapas para una búsqueda con señal de relevancia.
    ///
    /// El piso `min_tokens` y el techo `max_tokens` acotan el presupuesto total, y ese total se
    /// reparte respetando la proporción `search_high_percent : search_rest_percent`.
    pub fn search_budgets(output: &Output, raw_tokens: usize) -> Option<SearchBudgets> {
        let total_pct = search_percent(output);
        let total_tokens =
            Self::ceiling(raw_tokens, total_pct, output.min_tokens, output.max_tokens)?;
        Some(SearchBudgets::split(output, total_tokens))
    }
}

/// Las líneas que entraron en un techo indicativo.
#[derive(Debug, PartialEq, Eq)]
pub struct Taken {
    /// Las líneas elegidas, cada una con su salto.
    pub text: String,
    /// Cuántas líneas de la entrada entraron.
    pub lines: usize,
    /// La primera superaba sola el techo y se cortó.
    pub clipped: bool,
}

/// Techo de seguridad indicativo: junta líneas enteras hasta `ceiling` tokens, sin rellenar.
///
/// Solo se corta una línea cuando la primera supera sola el techo (JSON o código minificado, un
/// log en una línea): sin ese corte el techo no acotaría nada, y sin ella no saldría nada.
pub fn take_lines<S: AsRef<str>>(lines: impl IntoIterator<Item = S>, ceiling: usize) -> Taken {
    let mut taken = Taken {
        text: String::new(),
        lines: 0,
        clipped: false,
    };
    let mut used = 0;
    for line in lines {
        let line = line.as_ref();
        let tokens = estimate_tokens(line) + 1;
        if used + tokens > ceiling {
            if taken.lines == 0 {
                taken.text = format!("{}\n", clip(line, chars_for(ceiling)));
                taken.lines = 1;
                taken.clipped = true;
            }
            break;
        }
        used += tokens;
        taken.text.push_str(line);
        taken.text.push('\n');
        taken.lines += 1;
    }
    taken
}

/// Invariante universal «nunca más pesado que el original».
///
/// Si la salida formateada (`candidate`, con extractos, cabeceras y notas) supera en caracteres
/// al crudo original (`raw_chars`), se descarta y se devuelve `fallback()`.
pub fn keep_if_smaller(
    candidate: String,
    raw_chars: usize,
    fallback: impl FnOnce() -> String,
) -> String {
    if candidate.chars().count() > raw_chars {
        fallback()
    } else {
        candidate
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proportional_ceiling_skips_below_or_equal_min_and_is_monotonic() {
        // debajo o igual al piso: no recorta por porcentaje
        assert_eq!(Proportional::ceiling(0, 40, 600, 5000), None);
        assert_eq!(Proportional::ceiling(420, 40, 600, 5000), None);
        assert_eq!(Proportional::ceiling(600, 40, 600, 5000), None);
        // justo arriba del piso: nunca baja de min_tokens ni supera raw_tokens
        assert_eq!(Proportional::ceiling(601, 40, 600, 5000), Some(600));
        assert_eq!(Proportional::ceiling(700, 40, 600, 5000), Some(600));
        // escalado proporcional en el tramo medio
        assert_eq!(Proportional::ceiling(2000, 40, 600, 5000), Some(800));
        assert_eq!(Proportional::ceiling(5000, 40, 600, 5000), Some(2000));
        // tope en max_tokens ante entradas masivas
        assert_eq!(Proportional::ceiling(150_000, 40, 600, 5000), Some(5000));
    }

    #[test]
    fn search_budgets_split_proportionally_and_respect_bounds() {
        let out = Output::default();
        assert_eq!(Proportional::search_budgets(&out, 600), None);

        // 700 > 600: el total queda en el piso 600 y se reparte 40:20 (400/200)
        assert_eq!(
            Proportional::search_budgets(&out, 700),
            Some(SearchBudgets {
                high_tokens: 400,
                rest_tokens: 200,
                total_tokens: 600,
            })
        );

        // 2000: 40% = 800, 20% = 400, total = 1200
        assert_eq!(
            Proportional::search_budgets(&out, 2000),
            Some(SearchBudgets {
                high_tokens: 800,
                rest_tokens: 400,
                total_tokens: 1200,
            })
        );

        // 150.000: tope total 5000, repartido 2:1
        assert_eq!(
            Proportional::search_budgets(&out, 150_000),
            Some(SearchBudgets {
                high_tokens: 3333,
                rest_tokens: 1667,
                total_tokens: 5000,
            })
        );

        // sin etapa baja (search_rest_percent = 0)
        let high_only = Output {
            search_rest_percent: 0,
            ..out
        };
        assert_eq!(
            Proportional::search_budgets(&high_only, 2000),
            Some(SearchBudgets {
                high_tokens: 800,
                rest_tokens: 0,
                total_tokens: 800,
            })
        );
    }

    #[test]
    fn take_lines_keeps_whole_lines_and_clips_only_a_first_line_over_the_ceiling() {
        let line = "word ".repeat(20);
        let taken = take_lines([&line, &line, &line], 2 * (estimate_tokens(&line) + 1));
        assert_eq!((taken.lines, taken.clipped), (2, false));
        assert_eq!(taken.text, format!("{line}\n{line}\n"));

        let minified = "a".repeat(400_000);
        let taken = take_lines([&minified, &line], 100);
        assert_eq!((taken.lines, taken.clipped), (1, true));
        assert!(taken.text.chars().count() <= chars_for(100) + 2);
    }

    #[test]
    fn keep_if_smaller_discards_larger_candidates_and_keeps_smaller_or_equal() {
        let kept = keep_if_smaller("short".into(), 5, || "fallback".into());
        assert_eq!(kept, "short");

        let smaller = keep_if_smaller("ok".into(), 5, || "fallback".into());
        assert_eq!(smaller, "ok");

        let discarded = keep_if_smaller("too long".into(), 5, || "original".into());
        assert_eq!(discarded, "original");

        // cuenta caracteres, no bytes (UTF-8)
        let utf8 = keep_if_smaller("áéíóú".into(), 5, || "original".into());
        assert_eq!(utf8, "áéíóú");
    }
}
