//! Secretos dichos en una frase: `mi clave es …`, `password hunter2`, `la contraseña del server es
//! …`. El valor tiene que ir pegado a la palabra o a su conector; nunca se busca más lejos, porque
//! una ventana ancha taparía GUIDs y hashes que solo están cerca.
use std::sync::LazyLock;

use regex::{Captures, Regex};

use super::value::{
    has_secret_shape, is_code, is_identifier, is_nothing, is_number, is_path_or_url, is_pin,
};
use super::{Kind, mask_matches};

static PHRASE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)\b(contraseña|contrasena|password|passphrase|clave|api\s+key|apikey|token|secreto|secret",
        r"|tarjeta|pin|cbu|cvu|credencial)\b",
        // grupo 2: conector directo; sin él, un espacio o «del server es»
        r"(?:(\s+(?:es|is|era|was)\s+|\s*(?:[:=]|->|=>)\s*)",
        r"|(?:\s+(?:de|del|of|for|to|para)(?:\s+(?:la|el|the|mi|my))?\s+[\w.-]{1,30}){1,2}",
        r"\s+(?:es|is|era|was)\s+",
        r"|\s+)",
        r#"(?:"([^"\n]{1,120})"|'([^'\n]{1,120})'|`([^`\n]{1,120})`|\[([^\[\]\n]{1,120})\]"#,
        r#"|([^\s,;()\[\]"'`]{4,}))"#,
    ))
    .unwrap()
});

pub(super) fn mask_phrases(text: &str) -> String {
    mask_matches(text, &PHRASE, |caps| {
        let kind = kind_of(&caps[1]);
        let direct = caps.get(2).is_some();
        if let Some(quoted) = (3..=6).find_map(|i| caps.get(i)) {
            let inner = quoted.as_str().trim();
            if !inner.starts_with(|c: char| c.is_alphanumeric() || "$!@#%&*_-+/.<".contains(c)) {
                // la comilla cierra lo anterior: en `password=`, `token` la coma está entre las dos
                return None;
            }
            return quoted_secret(caps, kind, direct, inner).then(|| (quoted.range(), kind));
        }
        let raw = caps.get(7)?;
        let val = raw
            .as_str()
            .trim_end_matches(['.', ',', ';', '!', '?', ':']);
        bare_secret(kind, direct, val).then(|| (raw.start()..raw.start() + val.len(), kind))
    })
}

fn kind_of(trigger: &str) -> Kind {
    match trigger.to_lowercase().as_str() {
        "contraseña" | "contrasena" | "password" | "passphrase" | "clave" => Kind::Password,
        "token" => Kind::Token,
        "secreto" | "secret" => Kind::Secret,
        "pin" => Kind::Pin,
        "tarjeta" => Kind::Card,
        "cbu" | "cvu" | "credencial" => Kind::Data,
        _ => Kind::Key,
    }
}

/// Entre comillas, una contraseña puede ser una frase. «Clave» también es el nombre de un ajuste
/// (la clave es "recall.points"), así que pide lo mismo que lo demás: forma de secreto.
fn quoted_secret(caps: &Captures, kind: Kind, direct: bool, inner: &str) -> bool {
    if is_nothing(inner) || is_path_or_url(inner) || is_code(inner) {
        return false;
    }
    if direct && kind == Kind::Password && !caps[1].eq_ignore_ascii_case("clave") {
        return true;
    }
    if direct && inner.contains(char::is_whitespace) {
        return inner.bytes().any(|b| b.is_ascii_digit());
    }
    bare_secret(kind, direct, inner)
}

fn bare_secret(kind: Kind, direct: bool, val: &str) -> bool {
    if is_nothing(val) || is_path_or_url(val) || is_code(val) {
        return false;
    }
    if kind == Kind::Pin {
        return is_pin(val);
    }
    if is_number(val) {
        // «token 128000» sin conector es una cantidad
        return direct || matches!(kind, Kind::Password | Kind::Card | Kind::Data);
    }
    has_secret_shape(val) && (direct || !is_identifier(val))
}
