//! Cuánto responde una línea de la memoria de sesiones a una consulta de `recall`, sin LLM:
//! similitud Blink más las palabras de la consulta que aparecen en la línea. Si la consulta
//! nombra el título del tema, eso cuenta aparte: no diluye las demás palabras y suma un bono.
//!
//! Números medidos el 2026-12-10 (spec `2612100200-recall-y-web`, paso 01) con el fixture del
//! bench (Faro y Delta) y una copia local de una memoria real (201 temas de un proyecto, 14
//! consultas con tema esperado y 11 ajenas): el peor ajeno da 0,388 y el acierto más bajo 0,402.
use crate::semantic::dot;
use crate::tokenize::{fold, is_filler, tokenize};

/// Puntaje mínimo de una línea con Blink (0,7 × similitud + 0,3 × palabras + bono de título).
const MIN_SCORE: f32 = 0.39;
/// Puntaje mínimo sin Blink (línea o consulta sin vector): solo palabras y bono de título.
const MIN_LEXICAL: f32 = 0.5;
/// Peso de la similitud frente a las palabras de la consulta presentes en la línea.
const SEMANTIC_WEIGHT: f32 = 0.7;
/// Lo que suma que la consulta nombre el título del tema («Faro tamaño de lote»).
const TITLE_BONUS: f32 = 0.2;
/// Peso de las palabras que están en los tags del tema y no en la línea: si no, todas las
/// líneas de un tema con muchos tags empatan.
const TAG_WEIGHT: f32 = 0.5;
/// Letras iniciales que bastan para que dos palabras coincidan: «extracción» encuentra
/// «extraer» y «extraction», y «decidimos» encuentra «decidió».
const PREFIX: usize = 5;
/// Letras mínimas de una palabra para que su plural cuente como ella (`lote`/`lotes`).
const PLURAL_STEM: usize = 3;

/// Las palabras de una consulta que dicen de qué se trata (plegadas, sin las de pregunta).
pub(super) struct Terms {
    words: Vec<String>,
}

impl Terms {
    pub fn new(text: &str) -> Self {
        let words = tokenize(&fold(text))
            .into_iter()
            .filter(|w| !is_filler(w))
            .collect();
        Self { words }
    }

    /// Cómo puntuar las líneas de un tema: las palabras que nombran su título se apartan.
    pub fn for_topic<'a>(
        &self,
        title: &str,
        tags: &[String],
        query: Option<&'a [f32]>,
    ) -> Scorer<'a> {
        let title = tokenize(&fold(title));
        let (named, rest): (Vec<&String>, Vec<&String>) = self
            .words
            .iter()
            .partition(|w| title.iter().any(|t| same_word(w, t)));
        Scorer {
            rest: rest.into_iter().cloned().collect(),
            named: !named.is_empty(),
            tags: fold(&tags.join(" ")),
            query,
        }
    }
}

/// El puntaje de las líneas de un tema para una consulta.
pub(super) struct Scorer<'a> {
    /// Palabras de la consulta que no nombran el título.
    rest: Vec<String>,
    named: bool,
    /// Tags del tema, plegados.
    tags: String,
    query: Option<&'a [f32]>,
}

impl Scorer<'_> {
    /// La consulta es el título del tema y nada más: el tema entero responde.
    pub fn is_the_title(&self) -> bool {
        self.named && self.rest.is_empty()
    }

    /// Puntaje de una línea si llega al mínimo, `None` si no responde. El mínimo depende de si
    /// hay similitud: sin Blink las palabras solas tienen que pesar más.
    pub fn line(&self, text: &str, vector: Option<&[f32]>) -> Option<f32> {
        let min = if self.semantic(vector).is_some() {
            MIN_SCORE
        } else {
            MIN_LEXICAL
        };
        Some(self.score(text, vector)).filter(|s| *s >= min)
    }

    /// Puntaje de una línea sin mínimo: ordena los temas que la consulta nombra por su título,
    /// que responden enteros pero no por eso valen más que una línea que responde de verdad.
    pub fn score(&self, text: &str, vector: Option<&[f32]>) -> f32 {
        let words =
            lexical(&self.rest, &fold(text)).max(TAG_WEIGHT * lexical(&self.rest, &self.tags));
        let bonus = if self.named { TITLE_BONUS } else { 0.0 };
        match self.semantic(vector) {
            Some(similarity) => {
                SEMANTIC_WEIGHT * similarity + (1.0 - SEMANTIC_WEIGHT) * words + bonus
            }
            None => words + bonus,
        }
    }

    /// Similitud de la línea con la consulta, si las dos tienen vector.
    fn semantic(&self, vector: Option<&[f32]>) -> Option<f32> {
        Some(dot(self.query?, vector?))
    }
}

/// Parte de `words` que aparece en `text` (ya plegado).
fn lexical(words: &[String], text: &str) -> f32 {
    if words.is_empty() {
        return 0.0;
    }
    let tokens = tokenize(text);
    let hits = words
        .iter()
        .filter(|w| tokens.iter().any(|t| same_word(w, t)))
        .count();
    hits as f32 / words.len() as f32
}

/// Dos palabras plegadas son la misma: enteras, una plural de la otra (`-s`, `-es`) o con las
/// mismas [`PREFIX`] primeras letras. Sin stemmer: el plural cubre las palabras cortas, donde el
/// prefijo no alcanza.
fn same_word(a: &str, b: &str) -> bool {
    if a == b || is_plural_of(a, b) || is_plural_of(b, a) {
        return true;
    }
    let head = |s: &str| s.chars().take(PREFIX).collect::<String>();
    a.chars().count() >= PREFIX && b.chars().count() >= PREFIX && head(a) == head(b)
}

fn is_plural_of(plural: &str, word: &str) -> bool {
    word.chars().count() >= PLURAL_STEM
        && plural
            .strip_prefix(word)
            .is_some_and(|end| end == "s" || end == "es")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scorer<'a>(query: &str, title: &str, q: Option<&'a [f32]>) -> Scorer<'a> {
        Terms::new(query).for_topic(title, &[], q)
    }

    #[test]
    fn plurals_and_prefixes_are_the_same_word() {
        assert!(same_word("lote", "lotes"));
        assert!(same_word("reunion", "reuniones"));
        assert!(same_word("decidimos", "decidio"));
        assert!(!same_word("lo", "los"));
        assert!(!same_word("lote", "lotería"));
    }

    #[test]
    fn the_title_does_not_dilute_the_other_words() {
        // «faro» nombra el tema: «lote» sola decide la línea
        let s = scorer("Faro tamaño de lote", "Faro", None);
        assert!(!s.is_the_title());
        let line = "Decisión: lotes de 40 porque con 80 se agotaba la memoria.";
        assert!(s.line(line, None).is_some());
        assert!(
            s.line("Exportación: CSV para el importador.", None)
                .is_none()
        );
    }

    #[test]
    fn a_query_that_is_only_the_title_names_the_whole_topic() {
        assert!(scorer("Faro", "Faro", None).is_the_title());
        assert!(scorer("¿cómo quedó Faro?", "Faro", None).is_the_title());
        assert!(!scorer("Delta", "Faro", None).is_the_title());
    }

    #[test]
    fn similarity_decides_with_blink_and_words_without_it() {
        let q = [1.0, 0.0];
        let near = [0.6, 0.8];
        let far = [0.1, 0.995];
        let s = scorer("tamaño", "Otro", Some(&q));
        // 0,7 × 0,6 = 0,42: llega aunque no comparta palabras
        assert!(s.line("Decisión de lotes.", Some(&near)).is_some());
        assert!(s.line("Decisión de lotes.", Some(&far)).is_none());
        // sin vector en la línea, cuentan las palabras
        assert!(s.line("El tamaño quedó en 40.", None).is_some());
    }
}
