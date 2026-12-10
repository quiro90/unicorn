//! Tokenizador: partes de `camelCase`/`PascalCase`/`snake_case` más el identificador completo,
//! en minúsculas; en las escrituras sin espacios (chino, japonés, tailandés…), sus palabras.
use std::sync::LazyLock;

use icu_segmenter::WordSegmenter;
use icu_segmenter::options::WordBreakInvariantOptions;
// `unicode-normalization-alignments` y `unicode_categories` ya vienen con `tokenizers`: usarlas
// no agrega código al binario. La API es la de `unicode-normalization`.
use unicode_categories::UnicodeCategories;
use unicode_normalization_alignments::UnicodeNormalization;

// una lista de palabras: por grupos de idioma, no una por línea
#[rustfmt::skip]
const STOPWORDS: &[&str] = &[
    "the", "of", "and", "to", "in", "is", "it", "for", "on", "with", "as", "at", "by", "an", "or",
    "de", "la", "el", "en", "los", "las", "un", "una", "y", "que", "del", "por", "con", "para",
    "se", "es",
    // chino, tailandés y coreano: palabras de función y de pregunta que la segmentación deja
    // sueltas (el japonés no las necesita: sus partículas son hiragana y se descartan).
    // Medidas en bench/multilingue (unicorn-multilingue, pasos 03 y 04).
    "的", "了", "是", "在", "和", "与", "及", "或", "会", "要", "能", "怎样", "怎么", "什么",
    "哪些", "如何", "为什么", "吗", "呢", "这", "那", "有", "被", "把", "将", "对", "得", "到",
    "ที่", "ของ", "และ", "ใน", "จะ", "เป็น", "มี", "ได้", "ให้", "ไม่", "การ", "ความ", "คือ", "อะไร",
    "อย่างไร", "เมื่อ", "ซึ่ง", "กับ", "แล้ว", "ว่า", "หรือ", "เกิด", "ขึ้น",
    "어떻게", "무엇", "무엇인가요", "어떤", "그리고", "및", "또는",
    // italiano, alemán, ruso, árabe (también en la forma de `fold`) e hindi: una sola lista para
    // todos, sin detectar el idioma. Sin palabras que choquen con código (`non`, `des`, `su`).
    "il", "lo", "gli", "della", "delle", "dei", "degli", "nel", "nella", "nei", "nello", "alla",
    "alle", "al", "ai", "che", "di", "da", "uno", "sono", "quando", "cosa", "viene", "vengono",
    "essere", "questo", "questa", "più", "anche",
    "der", "das", "den", "dem", "ein", "eine", "einen", "einem", "und", "oder", "ist", "sind",
    "wird", "werden", "mit", "von", "zu", "zum", "zur", "auf", "für", "bei", "nicht", "auch",
    "sich", "wie", "was", "wenn", "dass",
    "во", "не", "на", "что", "как", "со", "по", "из", "от", "для", "это", "этот", "при", "или",
    "но", "то", "же", "когда", "есть", "быть", "бы", "ли",
    "في", "من", "على", "إلى", "الى", "الي", "عن", "مع", "هذا", "هذه", "ذلك", "التي", "الذي", "او",
    "أو", "ثم", "كيف", "ماذا", "عندما", "يكون", "هو", "هي", "ما", "لا", "قد", "كل",
    "का", "की", "के", "में", "से", "को", "पर", "और", "या", "यह", "वह", "है", "हैं", "था", "थे",
    "क्या", "कैसे", "जब", "तो", "होता", "होती", "होते", "एक", "भी", "ने", "लिए",
];

pub fn is_stopword(t: &str) -> bool {
    STOPWORDS.contains(&t)
}

/// Carácter que forma parte de una palabra. Las marcas combinantes cuentan: en devanagari el
/// virama (`्`) y en tailandés los tonos no son alfanuméricos y partían las palabras.
pub(crate) fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c.is_mark() || matches!(c, '\u{200C}' | '\u{200D}')
}

/// Escritura de un carácter: con espacios entre palabras o sin ellos. Kanji e hiragana van
/// aparte porque tienen reglas propias (`is_searchable`, `is_hiragana_only`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Script {
    Spaced,
    Han,
    Hiragana,
    /// Katakana, tailandés, laosiano, birmano y jemer.
    Unspaced,
}

fn script(c: char) -> Script {
    match c as u32 {
        0x3005 | 0x3007 | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF => Script::Han,
        0x20000..=0x3134F => Script::Han,
        0x3041..=0x309F => Script::Hiragana,
        0x30A0..=0x30FF | 0x31F0..=0x31FF | 0xFF66..=0xFF9F => Script::Unspaced,
        0x0E00..=0x0EFF | 0x1000..=0x109F | 0x1780..=0x17FF => Script::Unspaced,
        _ => Script::Spaced,
    }
}

/// El texto tiene letras de una escritura sin espacios entre palabras.
pub(crate) fn has_unspaced(text: &str) -> bool {
    text.chars().any(|c| script(c) != Script::Spaced)
}

/// Segmentador de palabras de ICU4X: diccionario para chino y japonés, LSTM para tailandés,
/// laosiano, jemer y birmano. Se carga una vez por proceso.
static WORDS: LazyLock<icu_segmenter::WordSegmenterBorrowed<'static>> =
    LazyLock::new(|| WordSegmenter::new_auto(WordBreakInvariantOptions::default()));

/// Partes de un tramo de caracteres de palabra: los identificadores se parten en
/// camel/Pascal/snake y los tramos sin espacios, en sus palabras.
pub fn split_words(run: &str) -> Vec<String> {
    // camino rápido: casi todo el texto (código, idiomas con espacios) no necesita segmentar
    if !has_unspaced(run) {
        return split_identifier(run);
    }
    let mut parts = vec![];
    for (spaced, piece) in pieces(run) {
        if spaced {
            parts.extend(split_identifier(piece));
        } else {
            parts.extend(segment(piece));
        }
    }
    parts
}

/// Tramos con espacios y sin espacios, en orden (`JSONパーサー` → `JSON`, `パーサー`).
fn pieces(run: &str) -> Vec<(bool, &str)> {
    let mut out = vec![];
    let mut start = 0;
    let mut current: Option<bool> = None;
    for (i, c) in run.char_indices() {
        // una marca sigue a su letra
        if c.is_mark() {
            continue;
        }
        let spaced = script(c) == Script::Spaced;
        if let Some(previous) = current
            && previous != spaced
        {
            out.push((previous, &run[start..i]));
            start = i;
        }
        current = Some(spaced);
    }
    if start < run.len() {
        out.push((current.unwrap_or(true), &run[start..]));
    }
    out
}

/// Palabras de un tramo sin espacios, en minúsculas (el ancho completo lo resuelve `fold`).
fn segment(piece: &str) -> Vec<String> {
    let mut out = vec![];
    let mut start = 0;
    for (end, kind) in WORDS.segment_str(piece).iter_with_word_type() {
        if end > start && kind.is_word_like() {
            out.push(piece[start..end].to_lowercase());
        }
        start = end;
    }
    out
}

/// Una palabra solo de hiragana es gramática (partículas, terminaciones): no sirve para buscar.
fn is_hiragana_only(t: &str) -> bool {
    t.chars().all(|c| script(c) == Script::Hiragana)
}

/// Divide un identificador (`[alfanumérico_]+`) en partes camel/Pascal/snake; letras y
/// números van juntos (`bm25_k1` → bm25, k1).
pub fn split_identifier(ident: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    for seg in ident.split('_').filter(|s| !s.is_empty()) {
        let chars: Vec<char> = seg.chars().collect();
        let mut cur = String::new();
        for (i, &c) in chars.iter().enumerate() {
            if i > 0 {
                let p = chars[i - 1];
                let next = chars.get(i + 1).copied();
                // letras y números quedan juntos: `bm25`, `k1`, `gpt2`, `int32`
                let boundary = (p.is_lowercase() && c.is_uppercase())
                    // HTTPServer -> HTTP | Server
                    || (p.is_uppercase()
                        && c.is_uppercase()
                        && next.is_some_and(|n| n.is_lowercase()));
                if boundary {
                    parts.push(std::mem::take(&mut cur));
                }
            }
            cur.push(c);
        }
        if !cur.is_empty() {
            parts.push(cur);
        }
    }
    parts.into_iter().map(|p| p.to_lowercase()).collect()
}

/// Palabras de un pedido que no nombran el tema: de pregunta («cómo quedó el prompt» busca
/// «prompt») y de comparación («a vs b»). Van aparte de las stopwords porque en el código sí
/// pueden importar (`when`, `do`). Plegadas, como las deja [`fold`].
#[rustfmt::skip]
const FILLERS: &[&str] = &[
    "como", "quedo", "quedaron", "quedamos", "cual", "cuales", "donde", "cuando", "hicimos",
    "dijimos", "sobre", "what", "how", "which", "where", "when", "did", "we", "was", "were",
    "about", "does", "do", "vs", "versus",
];

/// Palabra (plegada) que pregunta o compara pero no dice de qué se trata.
pub fn is_filler(t: &str) -> bool {
    FILLERS.contains(&t)
}

/// Token que sirve para buscar: 2 caracteres o un kanji, sin palabras vacías ni gramática.
pub(crate) fn is_searchable(t: &str) -> bool {
    let mut chars = t.chars();
    let long_enough = match (chars.next(), chars.next()) {
        (Some(_), Some(_)) => true,
        // un solo kanji es una palabra (`値`, `表`)
        (Some(c), None) => script(c) == Script::Han,
        _ => false,
    };
    long_enough && !is_stopword(t) && !is_hiragana_only(t)
}

/// Tokens (con repeticiones, en orden de aparición) de un texto.
pub fn tokenize(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for ident in text.split(|c: char| !is_word_char(c)) {
        if ident.is_empty() {
            continue;
        }
        let parts = split_words(ident);
        if parts.is_empty() {
            continue;
        }
        // el identificador entero solo tiene sentido en escrituras con espacios (`bm25_k1`)
        if parts.len() > 1 && !has_unspaced(ident) {
            let full = ident.to_lowercase();
            if is_searchable(&full) {
                out.push(full);
            }
        }
        out.extend(parts.into_iter().filter(|p| is_searchable(p)));
    }
    out
}

/// Tokens únicos preservando el orden.
pub fn unique_tokens(text: &str) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    tokenize(text)
        .into_iter()
        .filter(|t| seen.insert(t.clone()))
        .collect()
}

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

/// Colapsa los espacios y saltos de línea en espacios simples.
pub fn squeeze(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Tokens de `text` en su forma comparable: [`tokenize`] sobre [`fold`].
pub fn fold_tokens(text: &str) -> Vec<String> {
    tokenize(&fold(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camel_case() {
        assert_eq!(tokenize("setOpacity"), ["setopacity", "set", "opacity"]);
    }

    #[test]
    fn snake_case() {
        assert_eq!(
            tokenize("layer_opacity"),
            ["layer_opacity", "layer", "opacity"]
        );
    }

    #[test]
    fn acronym_and_digits() {
        // letras y números van juntos
        assert_eq!(tokenize("HTTPServer2"), ["httpserver2", "http", "server2"]);
        assert_eq!(tokenize("bm25_k1"), ["bm25_k1", "bm25", "k1"]);
    }

    #[test]
    fn stopwords_and_short() {
        assert_eq!(tokenize("the a layer de x"), ["layer"]);
    }

    #[test]
    fn plain_word_single_token() {
        assert_eq!(tokenize("Layer"), ["layer"]);
    }

    #[test]
    fn unspaced_scripts_split_into_words() {
        assert_eq!(
            tokenize("ユーザー認証が失敗しました"),
            ["ユーザー", "認証", "失敗"]
        );
        // el kanji suelto es una palabra; la gramática en hiragana no
        assert_eq!(
            tokenize("異なるキーが同じハッシュ値"),
            ["異なる", "キー", "同じ", "ハッシュ", "値"]
        );
        // `京都` no aparece dentro de `東京都`
        assert!(!tokenize("東京都の人口").contains(&"京都".to_string()));
        assert!(tokenize("不同的关键字").contains(&"关键".to_string()));
        assert_eq!(tokenize("การชนกัน (collision)"), ["ชน", "กัน", "collision"]);
        assert_eq!(tokenize("JSONパーサー"), ["json", "パーサー"]);
    }

    #[test]
    fn stopwords_of_other_languages() {
        assert_eq!(tokenize("cosa succede quando"), ["succede"]);
        assert_eq!(
            tokenize("wie zerlegt der Compiler"),
            ["zerlegt", "compiler"]
        );
        // en código, `non_null` conserva su sentido entero
        assert!(tokenize("non_null").contains(&"non".to_string()));
    }

    #[test]
    fn marks_stay_inside_the_word() {
        assert_eq!(tokenize("सेटिंग्स फ़ाइल"), ["सेटिंग्स", "फ़ाइल"]);
        assert_eq!(tokenize("사용자가 로그인하면"), ["사용자가", "로그인하면"]);
    }

    #[test]
    fn fold_tokens_folds_before_splitting() {
        assert_eq!(fold_tokens("Búsqueda rápida"), tokenize("busqueda rapida"));
        assert_eq!(squeeze("  a \n\t b  "), "a b");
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
}
