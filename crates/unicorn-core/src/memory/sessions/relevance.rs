//! Cuánto responde una línea de la memoria de sesiones a una consulta de `recall`, sin LLM:
//! similitud Blink más las palabras de la consulta que aparecen en la línea. Si la consulta
//! nombra el título del tema, eso cuenta aparte: no diluye las demás palabras y suma un bono.
//!
//! El bono decide si un punto responde, no su lugar: todos los puntos de un tema lo reciben, y en
//! una lista única un tema largo con una palabra en el título taparía a los demás.
//!
//! Números medidos el 2026-12-10 (spec `2612100200-recall-y-web`, paso 01) con el fixture del
//! bench (Faro y Delta) y una copia local de una memoria real (201 temas de un proyecto, 14
//! consultas con tema esperado y 11 ajenas): el peor ajeno da 0,388 y el acierto más bajo 0,402.
use std::collections::BTreeSet;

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
/// Peso, para ordenar, de una palabra que está en el título o los tags y no en el punto: dos así
/// valen menos que una dicha en el punto.
const CONTEXT_WEIGHT: f32 = 0.25;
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

    /// `word` (una palabra de un texto, con su puntuación) es una de la consulta.
    pub fn matches(&self, word: &str) -> bool {
        tokenize(&fold(word))
            .iter()
            .any(|t| self.words.iter().any(|w| same_word(w, t)))
    }

    /// La consulta (`text`) es este título: las mismas palabras, no solo algunas ni parecidas
    /// («instalación» no es «instalador»). Un título de puras palabras de pregunta también se
    /// puede pedir, escrito igual.
    pub fn are_the_title(&self, text: &str, title: &str) -> bool {
        if fold(text.trim()) == fold(title.trim()) {
            return true;
        }
        let raw_title = title;
        let title = Terms::new(title).words;
        let within =
            |a: &[String], b: &[String]| a.iter().all(|x| b.iter().any(|y| equal_or_plural(x, y)));
        !title.is_empty()
            && !self.words.is_empty()
            && within(&self.words, &title)
            && within(&title, &self.words)
            && numbers(text) == numbers(raw_title)
    }

    /// Cómo puntuar las líneas de un tema: las palabras que nombran su título se apartan.
    pub fn for_topic<'a>(
        &'a self,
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
            all: &self.words,
            rest: rest.into_iter().cloned().collect(),
            named: named.into_iter().cloned().collect(),
            tags: tokenize(&fold(&tags.join(" "))),
            query,
        }
    }
}

/// El puntaje de las líneas de un tema para una consulta.
pub(super) struct Scorer<'a> {
    /// Todas las palabras de la consulta.
    all: &'a [String],
    /// Palabras de la consulta que no nombran el título.
    rest: Vec<String>,
    /// Las que sí lo nombran.
    named: Vec<String>,
    /// Palabras de los tags del tema, plegadas.
    tags: Vec<String>,
    query: Option<&'a [f32]>,
}

impl Scorer<'_> {
    /// El lugar del punto entre los que responden a la consulta; `None` si no responde.
    pub fn evaluate(&self, text: &str, vector: Option<&[f32]>) -> Option<f32> {
        let text = tokenize(&fold(text));
        let similarity = self.similarity(vector);
        self.answers(&text, similarity)
            .then(|| self.rank(&text, similarity))
    }

    /// El mínimo depende de si hay similitud: sin Blink las palabras solas tienen que pesar más.
    fn answers(&self, text: &[String], similarity: Option<f32>) -> bool {
        let min = if similarity.is_some() {
            MIN_SCORE
        } else {
            MIN_LEXICAL
        };
        // si todas las palabras nombran el título no queda ninguna para buscar en el punto: valen
        // las mismas, y la mitad si están solo en el título
        let words = if self.rest.is_empty() {
            lexical(self.all, text).max(TAG_WEIGHT)
        } else {
            lexical(&self.rest, text).max(TAG_WEIGHT * lexical(&self.rest, &self.tags))
        };
        let bonus = if self.named.is_empty() {
            0.0
        } else {
            TITLE_BONUS
        };
        blend(similarity, words) + bonus >= min
    }

    /// Sin el bono de título: cada palabra de la consulta cuenta entera si está en el punto, y
    /// [`CONTEXT_WEIGHT`] si está solo en el título o en los tags del tema.
    fn rank(&self, text: &[String], similarity: Option<f32>) -> f32 {
        let total: f32 = self
            .all
            .iter()
            .map(|w| {
                if contains(text, w) {
                    1.0
                } else if self.named.contains(w) || contains(&self.tags, w) {
                    CONTEXT_WEIGHT
                } else {
                    0.0
                }
            })
            .sum();
        blend(similarity, total / self.all.len().max(1) as f32)
    }

    /// Similitud de la línea con la consulta, si las dos tienen vector.
    fn similarity(&self, vector: Option<&[f32]>) -> Option<f32> {
        Some(dot(self.query?, vector?))
    }
}

/// Similitud y palabras en un solo puntaje; sin similitud, solo palabras.
fn blend(similarity: Option<f32>, words: f32) -> f32 {
    match similarity {
        Some(similarity) => SEMANTIC_WEIGHT * similarity + (1.0 - SEMANTIC_WEIGHT) * words,
        None => words,
    }
}

/// Los números de un texto: las palabras sueltas de un dígito no se tokenizan, pero «versión 0.5.9»
/// no es el título «Versión».
fn numbers(text: &str) -> BTreeSet<&str> {
    text.split(|c: char| !c.is_ascii_digit())
        .filter(|n| !n.is_empty())
        .collect()
}

/// Parte de `words` que está en `text` (sus palabras, ya plegadas).
fn lexical(words: &[String], text: &[String]) -> f32 {
    if words.is_empty() {
        return 0.0;
    }
    words.iter().filter(|w| contains(text, w)).count() as f32 / words.len() as f32
}

fn contains(text: &[String], word: &str) -> bool {
    text.iter().any(|t| same_word(word, t))
}

/// Dos palabras plegadas son la misma: enteras, una plural de la otra (`-s`, `-es`) o con las
/// mismas [`PREFIX`] primeras letras. Sin stemmer: el plural cubre las palabras cortas, donde el
/// prefijo no alcanza.
fn same_word(a: &str, b: &str) -> bool {
    if equal_or_plural(a, b) {
        return true;
    }
    let head = |s: &str| s.chars().take(PREFIX).collect::<String>();
    a.chars().count() >= PREFIX && b.chars().count() >= PREFIX && head(a) == head(b)
}

fn equal_or_plural(a: &str, b: &str) -> bool {
    a == b || is_plural_of(a, b) || is_plural_of(b, a)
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

    fn answers(query: &str, title: &str, line: &str) -> bool {
        Terms::new(query)
            .for_topic(title, &[], None)
            .evaluate(line, None)
            .is_some()
    }

    fn titled(query: &str, title: &str) -> bool {
        Terms::new(query).are_the_title(query, title)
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
        let line = "Decisión: lotes de 40 porque con 80 se agotaba la memoria.";
        assert!(answers("Faro tamaño de lote", "Faro", line));
        let other = "Exportación: CSV para el importador.";
        assert!(!answers("Faro tamaño de lote", "Faro", other));
    }

    #[test]
    fn only_the_same_words_are_the_title() {
        assert!(titled("Faro", "Faro"));
        assert!(titled("¿cómo quedó Faro?", "Faro"));
        assert!(titled("cloud propuesta", "Propuesta Cloud"));
        assert!(!titled("Delta", "Faro"));
        assert!(!titled("instalador", "Cambios en el instalador"));
        assert!(!titled("instalador descarga", "instalador"));
        assert!(!titled("instalador", "instalación"));
        assert!(!titled("versión 0.5.9", "Versión"));
        // solo palabras de pregunta: hay que escribirlo igual
        assert!(titled("cómo quedó", "Cómo quedó"));
    }

    #[test]
    fn a_word_of_the_title_still_finds_the_lines_of_the_topic() {
        let title = "Cambios en el instalador";
        assert!(answers(
            "instalador",
            title,
            "El instalador conserva las claves."
        ));
        assert!(answers("instalador", title, "Se conservan las claves."));
    }

    #[test]
    fn the_title_bonus_does_not_count_for_the_order() {
        let terms = Terms::new("instalador descarga");
        let named = terms.for_topic("instalador", &[], None);
        let other = terms.for_topic("modelos", &[], None);
        let vague = named.rank(&tokenize(&fold("Se conservan las claves.")), None);
        let precise = other.rank(&tokenize(&fold("La descarga se reintenta.")), None);
        assert!(vague < precise, "{vague} {precise}");
    }

    #[test]
    fn similarity_decides_with_blink_and_words_without_it() {
        let q = [1.0, 0.0];
        let near = [0.6, 0.8];
        let far = [0.1, 0.995];
        let terms = Terms::new("tamaño");
        let s = terms.for_topic("Otro", &[], Some(&q));
        // 0,7 × 0,6 = 0,42: llega aunque no comparta palabras
        assert!(s.evaluate("Decisión de lotes.", Some(&near)).is_some());
        assert!(s.evaluate("Decisión de lotes.", Some(&far)).is_none());
        // sin vector en la línea, cuentan las palabras
        assert!(s.evaluate("El tamaño quedó en 40.", None).is_some());
    }
}
