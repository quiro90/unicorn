//! Secretos que se reconocen por su forma: bloques PEM, contraseñas en URLs, claves con prefijo
//! conocido, JWT y cabeceras `Bearer`/`Basic`.
use std::sync::LazyLock;

use regex::{Captures, Regex};

use super::Kind;

/// Un bloque entero o, si quedó cortado, su encabezado con las líneas de datos que lo siguen. Un
/// encabezado nombrado en una frase no es una clave: el resto del mensaje se conserva.
static PEM: LazyLock<Regex> = LazyLock::new(|| {
    const LABEL: &str = r"[A-Z0-9 ]*(?:PRIVATE KEY|CERTIFICATE|PGP PRIVATE KEY BLOCK)";
    const LINE_END: &str = r"(?:\r?\n|\\n)";
    Regex::new(&format!(
        "-----BEGIN {LABEL}-----(?:{}|{}|{})",
        format_args!(r"[\s\S]*?-----END {LABEL}-----"),
        format_args!(
            r"[ \t]*{LINE_END}(?:[A-Za-z-]+: [^\n]*\n)*\s*(?:[A-Za-z0-9+/=]+[ \t]*(?:{LINE_END}|\z))+(?:[A-Za-z0-9+/=]{{24,}})?"
        ),
        r"\s*[A-Za-z0-9+/=]{24,}(?:\s+[A-Za-z0-9+/=]{24,})*",
    ))
    .unwrap()
});

pub(super) fn mask_pem(text: &str) -> String {
    PEM.replace_all(text, Kind::Pem.marker()).into_owned()
}

static URL_PASSWORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\b[A-Za-z][A-Za-z0-9+.-]*://[^\s/:@]*:)[^\s/]+@").unwrap());

pub(super) fn mask_url_passwords(text: &str) -> String {
    URL_PASSWORD
        .replace_all(text, format!("${{1}}{}@", Kind::Password.marker()))
        .into_owned()
}

static KNOWN_KEYS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"\bsk-[A-Za-z0-9_-]{16,}",
        r"|\b(?:sk|rk)_(?:live|test)_[A-Za-z0-9]{16,}",
        r"|\bwhsec_[A-Za-z0-9]{16,}",
        r"|\bgh[pousr]_[A-Za-z0-9]{20,}",
        r"|\bgithub_pat_[A-Za-z0-9_]{20,}",
        r"|\bglpat-[A-Za-z0-9_-]{16,}",
        r"|\bxox[abprs]-[A-Za-z0-9-]{10,}",
        r"|\b(?:AKIA|ASIA)[0-9A-Z]{16}\b",
        r"|\bAIza[0-9A-Za-z_-]{35}",
        r"|\bhf_[A-Za-z0-9]{20,}",
        r"|\bgsk_[A-Za-z0-9]{20,}",
        r"|\bnvapi-[A-Za-z0-9_-]{20,}",
        r"|\bSG\.[A-Za-z0-9_-]{16,}\.[A-Za-z0-9_-]{16,}",
        r"|\bnpm_[A-Za-z0-9]{20,}",
        r"|\bpypi-[A-Za-z0-9_-]{20,}",
    ))
    .unwrap()
});

static JWT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\beyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]+").unwrap()
});

static BEARER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b((?:bearer|authorization:\s*(?:token|apikey))\s+)([A-Za-z0-9._~+/=-]{16,})")
        .unwrap()
});

static BASIC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(basic\s+)([A-Za-z0-9+/=]{12,})").unwrap());

pub(super) fn mask_known_tokens(text: &str) -> String {
    let text = KNOWN_KEYS.replace_all(text, Kind::Key.marker());
    let text = JWT.replace_all(&text, Kind::Token.marker());
    let text = mask_scheme(&text, &BEARER, Kind::Token);
    mask_scheme(&text, &BASIC, Kind::Key)
}

/// `Bearer …`, `Authorization: Token …` y `Basic …`. Son también palabras comunes en inglés («basic configuration»): lo que
/// sigue tiene que parecer codificado.
fn mask_scheme(text: &str, scheme: &Regex, kind: Kind) -> String {
    scheme
        .replace_all(text, |caps: &Captures| {
            if looks_encoded(&caps[2]) {
                format!("{}{}", &caps[1], kind.marker())
            } else {
                caps[0].to_owned()
            }
        })
        .into_owned()
}

/// Con números, relleno de base64 o varias mayúsculas entre minúsculas.
fn looks_encoded(val: &str) -> bool {
    let upper = val.bytes().filter(u8::is_ascii_uppercase).count();
    val.bytes().any(|b| b.is_ascii_digit() || b == b'=')
        || (upper >= 2 && val.bytes().any(|b| b.is_ascii_lowercase()))
}
