//! Secretos largos sueltos, sin prefijo conocido ni palabra cerca: regla estricta que deja pasar
//! hashes, UUIDs, rutas, URLs e identificadores de código.
use std::sync::LazyLock;

use regex::{Captures, Regex};

use super::Kind;

pub(super) static UUID: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$")
        .unwrap()
});

/// Una pieza sin espacios ni signos de código o de Markdown: en `{"tool":"Web"}`, `a::b(c)` y
/// `[Título](02-archivo.md)` cada parte se juzga sola, porque juntas parecen un texto al azar.
static PIECE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"[^\s()\[\]{}<>|"'`,;:]{32,}"#).unwrap());

/// Un nombre de archivo o de corrida: empieza con una fecha o termina con una extensión.
static FILE_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\d{4}-\d{2}-\d{2}[_T-]|\.[a-z]{1,5}$").unwrap());

/// Pasos de letra a número o al revés que tiene como mínimo una clave generada. Un identificador
/// (`accepts_300_and_1025`) los separa con guiones o casi no los tiene.
const MIN_ALTERNATIONS: usize = 3;

pub(super) fn mask_high_entropy(text: &str) -> String {
    PIECE
        .replace_all(text, |caps: &Captures| {
            let core = caps[0].trim_matches(['.', '!', '?']);
            if is_high_entropy_secret(core) {
                caps[0].replace(core, Kind::Data.marker())
            } else {
                caps[0].to_owned()
            }
        })
        .into_owned()
}

fn is_high_entropy_secret(piece: &str) -> bool {
    /// Huellas que se publican: no protegen nada.
    const DIGESTS: &[&str] = &["sha256-", "sha384-", "sha512-", "md5-"];
    if piece.len() < 32 || !piece.is_ascii() || piece.contains(['/', '\\']) {
        return false;
    }
    let lower = piece.to_ascii_lowercase();
    let is_hash = piece.bytes().all(|b| b.is_ascii_hexdigit()) || UUID.is_match(piece);
    if is_hash || FILE_NAME.is_match(piece) || DIGESTS.iter().any(|d| lower.starts_with(d)) {
        return false;
    }
    let has = |class: fn(&u8) -> bool| usize::from(piece.as_bytes().iter().any(class));
    let classes = has(u8::is_ascii_lowercase)
        + has(u8::is_ascii_uppercase)
        + has(u8::is_ascii_digit)
        + has(u8::is_ascii_punctuation);
    classes >= 3
        && alternations(piece) >= MIN_ALTERNATIONS
        && shannon_entropy(piece.as_bytes()) >= 4.0
}

fn alternations(piece: &str) -> usize {
    piece
        .as_bytes()
        .windows(2)
        .filter(|pair| {
            pair.iter().all(u8::is_ascii_alphanumeric)
                && pair[0].is_ascii_digit() != pair[1].is_ascii_digit()
        })
        .count()
}

fn shannon_entropy(bytes: &[u8]) -> f64 {
    let mut counts = [0u32; 256];
    for &b in bytes {
        counts[b as usize] += 1;
    }
    let len = bytes.len() as f64;
    let mut entropy = 0.0;
    for &c in &counts {
        if c > 0 {
            let p = c as f64 / len;
            entropy -= p * p.log2();
        }
    }
    entropy
}
