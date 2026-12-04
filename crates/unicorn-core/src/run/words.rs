//! Qué busca la IA: los términos del patrón, `--words` y `--weight`, normalizados como el
//! tokenizador (minúsculas, sin acentos, identificadores partidos).
// `unicode-normalization-alignments` y `unicode_categories` ya vienen con `tokenizers`: usarlas
// no agrega código al binario. La API es la de `unicode-normalization`.
use unicode_categories::UnicodeCategories;
use unicode_normalization_alignments::UnicodeNormalization;

use crate::tokenize::{is_searchable, is_stopword, is_word_char, split_words};

/// Forma comparable de un texto en cualquier escritura: compatibilidad Unicode (`ＡＰＩ` → `api`,
/// ligaduras), minúsculas, sin acentos latinos, griegos ni cirílicos (`Búsqueda` → `busqueda`) y
/// árabe sin vocales cortas ni variantes de alef (`أَلِف` → `الف`).
pub fn fold(s: &str) -> String {
    if s.is_ascii() {
        return s.to_ascii_lowercase();
    }
    let mut out = String::with_capacity(s.len());
    let mut strips_marks = false;
    let mut recompose = false;
    for original in s.chars() {
        // la mayoría del texto es ASCII aunque la línea no lo sea: sin descomponer, es rápido
        if original.is_ascii() {
            out.push(original.to_ascii_lowercase());
            strips_marks = original.is_ascii_alphabetic();
            continue;
        }
        for c in std::iter::once(original)
            .nfkd()
            .map(|(c, _)| c)
            .flat_map(char::to_lowercase)
        {
            if c.is_mark_nonspacing() || c.is_mark_spacing_combining() {
                // Solo las marcas que son acentos. En japonés (`が`), devanagari o tailandés la
                // marca es parte de la letra y quitarla cambia la palabra.
                if strips_marks || is_arabic_vowel_mark(c) {
                    continue;
                }
                recompose = true;
            } else {
                strips_marks = has_accent_marks(c);
                recompose |= is_hangul_jamo(c);
            }
            match c {
                'ـ' => {}
                'ة' => out.push('ه'),
                'ى' => out.push('ي'),
                c => out.push(c),
            }
        }
    }
    if !recompose {
        return out;
    }
    // recompone hangul, kana con dakuten y lo que la descomposición separó
    out.nfc().map(|(c, _)| c).collect()
}

fn is_hangul_jamo(c: char) -> bool {
    matches!(c as u32, 0x1100..=0x11FF)
}

/// Letra latina, griega o cirílica: sus marcas combinantes son acentos que se pueden quitar.
fn has_accent_marks(c: char) -> bool {
    matches!(c as u32, 0x41..=0x24F | 0x370..=0x52F | 0x1E00..=0x1FFF)
}

/// Harakat y hamza combinante del árabe (`َ ُ ِ ّ ْ ٔ`): se escriben o no según el texto.
fn is_arabic_vowel_mark(c: char) -> bool {
    matches!(c as u32, 0x64B..=0x65F | 0x670)
}

/// Palabras normalizadas de una lista (`pageBytes` → page, bytes), sin repetir.
pub fn normalize(words: &[String]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for w in words {
        // partir antes de `fold`, que pasa a minúsculas y borraría el corte de `pageBytes`
        for t in w.split(|c| !is_word_char(c)).flat_map(split_words) {
            let t = fold(&t);
            if is_searchable(&t) && !out.contains(&t) {
                out.push(t);
            }
        }
    }
    out
}

/// `--weight`: un término con `/` o comodines es una zona (ruta); si no, una palabra.
pub fn is_zone(term: &str) -> bool {
    term.contains(['/', '\\', '*', '?'])
}

/// Palabras literales de un patrón regex: sin escapes de clase (`\b`, `\w`), sin clases
/// `[...]` ni cuantificadores. `fn .*(combine|score)` → fn, combine, score.
pub fn pattern_words(pattern: &str) -> Vec<String> {
    let mut cleaned = String::new();
    let mut chars = pattern.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                // `\b`, `\w`, `\d`, `\s`… son clases; `\.` o `\(` son literales sin valor
                chars.next();
                cleaned.push(' ');
            }
            '[' => {
                for c in chars.by_ref() {
                    if c == ']' {
                        break;
                    }
                }
                cleaned.push(' ');
            }
            '{' => {
                for c in chars.by_ref() {
                    if c == '}' {
                        break;
                    }
                }
                cleaned.push(' ');
            }
            c if c.is_alphanumeric() || c == '_' => cleaned.push(c),
            _ => cleaned.push(' '),
        }
    }
    let mut out = vec![];
    for raw in cleaned.split_whitespace() {
        if raw.chars().count() < 2 {
            continue;
        }
        let folded = fold(raw.trim_matches('_'));
        if folded.chars().count() >= 2 && !out.contains(&folded) && !is_stopword(&folded) {
            out.push(folded);
        }
    }
    out
}

/// El patrón pide código: regex o un identificador (`snake_case`, `CamelCase`, `::`, `(`).
pub fn wants_code(pattern: &str) -> bool {
    let meta = pattern.contains(['(', ')', '|', '*', '+', '?', '\\', '[', '^', '$'])
        || pattern.contains("::")
        || pattern.contains(".*");
    let ident = pattern
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .any(|w| {
            w.contains('_') && w.len() > 2
                || (w.chars().next().is_some_and(char::is_uppercase)
                    && w.chars().skip(1).any(char::is_uppercase)
                    && w.chars().any(char::is_lowercase))
                || (w.chars().any(char::is_lowercase) && w.chars().skip(1).any(char::is_uppercase))
        });
    meta || ident
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_ignore_case_and_accents() {
        assert_eq!(
            normalize(&["Búsqueda".into(), "pageBytes".into()]),
            ["busqueda", "page", "bytes"]
        );
    }

    #[test]
    fn fold_compares_any_script() {
        assert_eq!(fold("Sesión ÑANDÚ"), "sesion nandu");
        assert_eq!(fold("ＡＰＩ ｶﾀｶﾅ"), "api カタカナ");
        assert_eq!(fold("Ärger Ελληνικά Ёлка"), "arger ελληνικα елка");
        // la marca es parte de la letra: no se quita
        assert_eq!(fold("が ぱ"), "が ぱ");
        assert_eq!(fold("सेटिंग्स"), "सेटिंग्स");
        assert_eq!(fold("ภาษาไทย"), "ภาษาไทย");
        assert_eq!(fold("사용자가"), "사용자가");
        // árabe con o sin harakat, alef con hamza, tatweel y ta marbuta
        assert_eq!(fold("الْمُسْتَخْدِمُ"), fold("المستخدم"));
        assert_eq!(fold("أحمد إلى آخر"), "احمد الي اخر");
        assert_eq!(fold("مكتبـــة"), "مكتبه");
    }

    #[test]
    fn literal_words_of_a_regex() {
        assert_eq!(
            pattern_words(r"fn .*(combine|score)\b"),
            ["fn", "combine", "score"]
        );
        assert_eq!(
            pattern_words(r"MAX_.*(SIZE|BYTES)"),
            ["max", "size", "bytes"]
        );
        assert_eq!(pattern_words(r"bm25_k1|[A-Z]{2}"), ["bm25_k1"]);
    }

    #[test]
    fn code_queries() {
        assert!(wants_code("fn combine("));
        assert!(!wants_code("combine score"));
        assert!(wants_code("context_weight"));
        assert!(wants_code("HighScore"));
        assert!(wants_code("a|b"));
    }

    #[test]
    fn zones_and_words() {
        assert!(is_zone("src/") && is_zone("*.rs") && !is_zone("decode"));
    }
}
