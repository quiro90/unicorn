//! Datos con validación propia: tarjetas (Luhn + IIN) con lo que va pegado detrás, CBU/CVU e
//! IBAN. El control matemático evita depender de las palabras de alrededor.
use std::sync::LazyLock;

use regex::Regex;

use super::Kind;

static CARD_CANDIDATE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b\d(?:[ -]\d|\d){12,24}\b").unwrap());

static CARD_EXPIRY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(?:0[1-9]|1[0-2])\s*/\s*(?:20\d{2}|\d{2})\b").unwrap());

static CARD_SHORT_CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b\d{3,4}\b").unwrap());

static EXPLICIT_CVV: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)\b(cvv2?|cvc2?|cid|security[_ ]?code)(\s*(?:[:=]|es|is)\s*)(["']?)\d{3,4}\b"#)
        .unwrap()
});

/// Ventana máxima tras una tarjeta detectada para tapar vencimiento y CVV/PIN pegados.
const POST_CARD_TAIL_CHARS: usize = 40;

pub(super) fn mask_cards(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0;

    for m in CARD_CANDIDATE.find_iter(text) {
        if m.start() < cursor {
            continue;
        }
        if !has_clean_boundaries(text, m.start(), m.end()) {
            continue;
        }
        let Some(card_rel_end) = find_valid_card_end(m.as_str()) else {
            continue;
        };
        let card_end = m.start() + card_rel_end;
        out.push_str(&text[cursor..m.start()]);
        out.push_str(Kind::Card.marker());

        let tail_end = post_card_tail_end(text, card_end);
        out.push_str(&mask_post_card_tail(&text[card_end..tail_end]));
        cursor = tail_end;
    }
    out.push_str(&text[cursor..]);

    EXPLICIT_CVV
        .replace_all(&out, format!("${{1}}${{2}}${{3}}{}", Kind::Card.marker()))
        .into_owned()
}

/// Limita la cola post-tarjeta a ~40 caracteres, máximo un salto de línea (nunca cruza `\n\n`).
fn post_card_tail_end(text: &str, start: usize) -> usize {
    let rest = &text[start..];
    let mut end = rest.len();
    let mut newlines = 0;
    for (count, (idx, ch)) in rest.char_indices().enumerate() {
        if count >= POST_CARD_TAIL_CHARS {
            end = idx;
            break;
        }
        if ch == '\n' {
            newlines += 1;
            if newlines >= 2 || rest[idx + 1..].starts_with('\n') {
                end = idx;
                break;
            }
        }
    }
    // No cortar en medio de otra tarjeta válida pegada inmediatamente después.
    if let Some(next_card) = CARD_CANDIDATE.find(&rest[..end])
        && find_valid_card_end(next_card.as_str()).is_some()
    {
        end = next_card.start();
    }
    start + end
}

/// Busca el fin de una tarjeta válida (Luhn + IIN) dentro de un candidato numérico con separadores.
/// Permite recortar números pegados atrás separados por espacio o guion (como `08/28` o `456`).
fn find_valid_card_end(span: &str) -> Option<usize> {
    let mut digits = Vec::with_capacity(20);
    let mut ends = Vec::with_capacity(20);
    for (idx, b) in span.bytes().enumerate() {
        if b.is_ascii_digit() {
            digits.push(b - b'0');
            ends.push(idx + 1);
        }
    }
    if digits.len() < 13 {
        return None;
    }
    if digits.len() <= 19 && is_valid_iin(&digits) && passes_luhn(&digits) {
        return Some(span.len());
    }
    let max_len = digits.len().saturating_sub(1).min(19);
    for len in (13..=max_len).rev() {
        let end = ends[len - 1];
        if matches!(span.as_bytes().get(end), Some(b' ' | b'-'))
            && is_valid_iin(&digits[..len])
            && passes_luhn(&digits[..len])
        {
            return Some(end);
        }
    }
    None
}

/// Vencimiento y códigos que siguen a la tarjeta. Un número corto es un código si viene pegado a
/// lo ya tapado (con una etiqueta de por medio como mucho) o si lo nombra su etiqueta: un año o una
/// cantidad más adelante en la frase no se toca.
fn mask_post_card_tail(tail: &str) -> String {
    let tail = CARD_EXPIRY.replace_all(tail, Kind::Card.marker());
    let mut out = String::with_capacity(tail.len());
    let mut last = 0;
    for m in CARD_SHORT_CODE.find_iter(&tail) {
        let before = &tail[last..m.start()];
        let before = before
            .rsplit_once(Kind::Card.marker())
            .map_or(before, |(_, after)| after);
        if is_currency_or_unit(&tail, m.start(), m.end()) || !introduces_a_code(before) {
            continue;
        }
        out.push_str(&tail[last..m.start()]);
        out.push_str(Kind::Card.marker());
        last = m.end();
    }
    out.push_str(&tail[last..]);
    out
}

fn introduces_a_code(before: &str) -> bool {
    const LABELS: &[&str] = &[
        "cvv",
        "cvv2",
        "cvc",
        "cvc2",
        "cid",
        "pin",
        "cod",
        "codigo",
        "código",
        "code",
        "seguridad",
    ];
    let words: Vec<String> = before
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    match words.last() {
        None => true,
        Some(last) => {
            LABELS.contains(&last.as_str())
                || (words.len() == 1
                    && !matches!(last.as_str(), "en" | "in" | "de" | "con" | "with"))
        }
    }
}

fn is_currency_or_unit(s: &str, start: usize, end: usize) -> bool {
    let before = s[..start].trim_end();
    if before.ends_with('$') || before.ends_with('€') || before.ends_with('£') {
        return true;
    }
    let before_upper = before.to_ascii_uppercase();
    if ["USD", "EUR", "ARS", "GBP"]
        .iter()
        .any(|c| before_upper.ends_with(c))
    {
        return true;
    }
    let after = s[end..].trim_start().to_ascii_lowercase();
    ["px", "ms", "kb", "mb", "gb", "hz", "%"]
        .iter()
        .any(|u| after.starts_with(u))
}

fn passes_luhn(digits: &[u8]) -> bool {
    let mut sum = 0u32;
    let mut double = false;
    for &d in digits.iter().rev() {
        let mut v = d as u32;
        if double {
            v *= 2;
            if v > 9 {
                v -= 9;
            }
        }
        sum += v;
        double = !double;
    }
    sum > 0 && sum.is_multiple_of(10)
}

fn is_valid_iin(d: &[u8]) -> bool {
    let len = d.len();
    if !(13..=19).contains(&len) {
        return false;
    }
    let p2 = d[0] as u16 * 10 + d[1] as u16;
    let p3 = p2 * 10 + d[2] as u16;
    let p4 = p3 * 10 + d[3] as u16;
    // Visa
    if d[0] == 4 && matches!(len, 13 | 16 | 19) {
        return true;
    }
    // Mastercard
    if len == 16 && ((51..=55).contains(&p2) || (2221..=2720).contains(&p4)) {
        return true;
    }
    // American Express
    if len == 15 && matches!(p2, 34 | 37) {
        return true;
    }
    // Discover
    if matches!(len, 16 | 19) && (p4 == 6011 || p2 == 65 || (644..=649).contains(&p3)) {
        return true;
    }
    // Diners Club
    if matches!(len, 14 | 16) && ((300..=305).contains(&p3) || matches!(p2, 36 | 38)) {
        return true;
    }
    // JCB
    len == 16 && (3528..=3589).contains(&p4)
}

static CBU_CANDIDATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d{22}").unwrap());

static IBAN_CANDIDATE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[A-Z]{2}\d{2}(?: ?[A-Z0-9]){11,30}").unwrap());

pub(super) fn mask_bank_accounts(text: &str) -> String {
    let text = replace_validated(text, &CBU_CANDIDATE, |s| {
        let digits: Vec<u8> = s.bytes().map(|b| b - b'0').collect();
        is_valid_cbu(&digits).then_some(s.len())
    });
    replace_validated(&text, &IBAN_CANDIDATE, valid_iban_end)
}

/// Dónde termina el IBAN con que empieza `span`: el patrón también se lleva la palabra en
/// mayúsculas que sigue (`… 0130 00 EUR`), así que se prueba hasta cada espacio.
fn valid_iban_end(span: &str) -> Option<usize> {
    std::iter::once(span.len())
        .chain(span.rmatch_indices(' ').map(|(i, _)| i))
        .find(|&end| is_valid_iban(&span[..end]))
}

fn is_valid_cbu(d: &[u8]) -> bool {
    if d.len() != 22 {
        return false;
    }
    let w1 = [7u32, 1, 3, 9, 7, 1, 3];
    let s1: u32 = d[0..7].iter().zip(w1).map(|(&x, w)| x as u32 * w).sum();
    if (10 - (s1 % 10)) % 10 != d[7] as u32 {
        return false;
    }
    let w2 = [3u32, 9, 7, 1, 3, 9, 7, 1, 3, 9, 7, 1, 3];
    let s2: u32 = d[8..21].iter().zip(w2).map(|(&x, w)| x as u32 * w).sum();
    (10 - (s2 % 10)) % 10 == d[21] as u32
}

fn is_valid_iban(raw: &str) -> bool {
    let compact: Vec<u8> = raw.bytes().filter(|&b| b != b' ').collect();
    if !(15..=34).contains(&compact.len()) {
        return false;
    }
    let mut rem = 0u32;
    for &b in compact[4..].iter().chain(&compact[..4]) {
        if b.is_ascii_digit() {
            rem = (rem * 10 + (b - b'0') as u32) % 97;
        } else if b.is_ascii_uppercase() {
            let v = (b - b'A' + 10) as u32;
            rem = (rem * 100 + v) % 97;
        } else {
            return false;
        }
    }
    rem == 1
}

fn has_clean_boundaries(text: &str, start: usize, end: usize) -> bool {
    let before_ok = text[..start]
        .chars()
        .next_back()
        .is_none_or(|c| !c.is_alphanumeric() && c != '_');
    let after_ok = text[end..]
        .chars()
        .next()
        .is_none_or(|c| !c.is_alphanumeric() && c != '_');
    before_ok && after_ok
}

/// Tapa los candidatos de `re` que `valid_end` acepta, hasta donde diga; tienen que estar sueltos.
fn replace_validated(text: &str, re: &Regex, valid_end: impl Fn(&str) -> Option<usize>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for m in re.find_iter(text) {
        let Some(end) = valid_end(m.as_str()).map(|len| m.start() + len) else {
            continue;
        };
        if !has_clean_boundaries(text, m.start(), end) {
            continue;
        }
        out.push_str(&text[last..m.start()]);
        out.push_str(Kind::Data.marker());
        last = end;
    }
    out.push_str(&text[last..]);
    out
}
