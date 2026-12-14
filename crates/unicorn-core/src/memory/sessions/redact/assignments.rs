//! Valores asignados a un nombre sensible: `.env`, JSON, YAML, TOML, código, connection strings,
//! opciones de línea de comandos y XML. El nombre dice qué es; el valor, si vale la pena taparlo.
use std::ops::Range;
use std::sync::LazyLock;

use regex::{Captures, Regex};

use super::value::{
    MIN_SECRET, has_secret_shape, is_code, is_identifier, is_nothing, is_number, is_path_or_url,
    is_pin,
};
use super::{Kind, mask_matches};

/// `nombre = valor`, `"nombre": "valor"`, `NOMBRE: &str = "valor"`.
static ASSIGNMENT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r#"([A-Za-z][A-Za-z0-9_.-]{1,60})["']?"#,
        r"(\s*:\s*(?:&\s*)?(?:'static\s+)?(?:str|String|string)\s*=\s*|\s*:=\s*|\s*[:=]\s*)",
        r#"(?:"([^"\n]*)"|'([^'\n]*)'|([^\s"',;{}\[\]]+))"#,
    ))
    .unwrap()
});

/// `;Password=…`: en una connection string el valor llega hasta el próximo `;`.
static CONNECTION_STRING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#";\s*([A-Za-z][A-Za-z ]{1,40})(=)([^;\s"']{4,})"#).unwrap());

/// `--password valor`.
static OPTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?:^|\s)--([A-Za-z][A-Za-z0-9-]*)(\s+)(?:"([^"\n]*)"|'([^'\n]*)'|([^\s"'-]\S*))"#)
        .unwrap()
});

/// `<password>valor</password>`.
static ELEMENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<([A-Za-z][\w.:-]*)(>)([^<>\n]{4,200})</").unwrap());

pub(super) fn mask_assignments(text: &str) -> String {
    let text = mask_matches(text, &CONNECTION_STRING, |caps| {
        let (kind, val) = (classify(&caps[1])?, caps.get(3)?);
        (!is_nothing(val.as_str()) && !is_code(val.as_str())).then(|| (val.range(), kind))
    });
    let assigned = mask_matches(&text, &ASSIGNMENT, |caps| {
        let (kind, span) = (classify(&caps[1])?, value(caps)?);
        // `clave=valor` sin espacios es un `.env` o una URL: ahí no hay prosa
        let tight = &caps[2] == "=";
        assigned_secret(&caps[1], kind, text[span.clone()].trim(), tight).then_some((span, kind))
    });
    let options = mask_matches(&assigned, &OPTION, |caps| shaped_secret(&assigned, caps));
    mask_matches(&options, &ELEMENT, |caps| shaped_secret(&options, caps))
}

/// Una opción o un elemento XML con un valor que parece un secreto. Sin `=` ni `:` de por medio, una
/// palabra puede ser el resto de la frase («--password es obligatorio»).
fn shaped_secret(text: &str, caps: &Captures) -> Option<(Range<usize>, Kind)> {
    let (kind, span) = (classify(&caps[1])?, value(caps)?);
    let val = text[span.clone()].trim();
    let plain = !is_nothing(val) && !is_path_or_url(val) && !is_code(val);
    let secret = has_secret_shape(val) || (kind == Kind::Pin && is_pin(val));
    (plain && secret).then_some((span, kind))
}

/// Dónde está el valor, sin sus comillas. Sin ellas se deja afuera la puntuación de la frase que lo
/// rodea: `(API_KEY=…)`, `` `API_KEY=…`. ``.
fn value(caps: &Captures) -> Option<Range<usize>> {
    let bare = caps.len() - 1;
    let m = (3..=bare).find_map(|i| caps.get(i).map(|m| (i, m)));
    let (group, m) = m?;
    let mut val = m.as_str();
    if group == bare {
        val = val.trim_end_matches(['.', '`']);
        if !val.contains('(') {
            val = val.trim_end_matches([')', '.', '`']);
        }
    }
    Some(m.start()..m.start() + val.len())
}

/// `val`, asignado a `name`, es un secreto. Una contraseña puede ser una palabra; en lo demás una
/// palabra casi siempre es prosa o código (`token: necesario`, `key: settings`).
fn assigned_secret(name: &str, kind: Kind, val: &str, tight: bool) -> bool {
    if is_nothing(val) || is_path_or_url(val) || is_code(val) {
        return false;
    }
    if kind == Kind::Pin {
        return is_pin(val);
    }
    if val.chars().count() < MIN_SECRET || repeats_the_name(name, val) {
        return false;
    }
    match kind {
        Kind::Password => true,
        Kind::GenericKey => {
            let digits = val.bytes().filter(u8::is_ascii_digit).count();
            val.len() >= 8 && digits >= 2 && has_secret_shape(val) && !is_identifier(val)
        }
        _ => is_number(val) || has_secret_shape(val) || (tight && is_long_word(val)),
    }
}

/// `SECRET=supersecreto`.
fn is_long_word(val: &str) -> bool {
    val.len() >= 8 && val.bytes().all(|b| b.is_ascii_alphabetic())
}

/// `password=user_password`, `token: token_v2`: pasa una variable, no escribe su valor.
fn repeats_the_name(name: &str, val: &str) -> bool {
    let named = words(name);
    val.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && named
            .last()
            .is_some_and(|last| words(val).iter().any(|w| w == last))
}

/// Las palabras de un nombre en minúsculas: `dbPassword`, `db_password` y `DB-PASSWORD` dan lo mismo.
fn words(name: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut previous_lower = false;
    let mut open = false;
    for c in name.chars() {
        if !c.is_ascii_alphanumeric() {
            open = false;
            continue;
        }
        if !open || (c.is_ascii_uppercase() && previous_lower) {
            out.push(String::new());
            open = true;
        }
        if let Some(word) = out.last_mut() {
            word.push(c.to_ascii_lowercase());
        }
        previous_lower = !c.is_ascii_uppercase();
    }
    out
}

/// Qué guarda un nombre, o `None` si no es sensible.
fn classify(name: &str) -> Option<Kind> {
    /// Finales que describen al secreto (`token_count`, `password_file`) en vez de contenerlo.
    const ABOUT: &[&str] = &[
        "id", "ids", "name", "type", "len", "length", "size", "count", "limit", "budget", "path",
        "file", "dir", "ttl", "secs", "seconds", "minutes", "hours", "expiry", "expires", "env",
        "field", "header", "prefix", "label", "hint", "policy", "required", "enabled", "index",
        "format", "kind", "version",
    ];
    /// `primary_key`, `public_key`: claves de esquema o que no son secretas.
    const OPEN_KEYS: &[&str] = &["primary", "foreign", "sort", "cache", "public", "partition"];
    const SECRET_KEYS: &[&str] = &[
        "apikey",
        "privatekey",
        "accesskey",
        "clientkey",
        "secretkey",
        "signingkey",
        "accountkey",
        "encryptionkey",
        "masterkey",
        "authkey",
        "servicekey",
        "licensekey",
    ];
    let words = words(name);
    let (first, last) = (words.first()?.as_str(), words.last()?.as_str());
    let has = |w: &str| words.iter().any(|x| x == w);
    let joined = words.concat();
    if ABOUT.contains(&last) || has("tokens") || matches!(first, "max" | "min" | "num") {
        return None;
    }
    if ["password", "passwd", "passphrase"]
        .iter()
        .any(|p| joined.contains(p))
        || last == "pwd"
        || (last == "pass" && words.len() > 1)
    {
        return Some(Kind::Password);
    }
    if has("token") || joined.ends_with("token") || joined == "bearer" {
        return Some(Kind::Token);
    }
    if last == "key" && words.len() > 1 && OPEN_KEYS.contains(&words[words.len() - 2].as_str()) {
        return None;
    }
    if SECRET_KEYS.iter().any(|k| joined.contains(k)) {
        return Some(Kind::Key);
    }
    if last == "key" {
        return Some(Kind::GenericKey);
    }
    // `pass: 12 tests` también es un resultado: pide forma de clave, como lo demás
    if last == "pass" {
        return Some(Kind::Secret);
    }
    if last == "pin" {
        return Some(Kind::Pin);
    }
    let secret = [
        "secret",
        "secrets",
        "credential",
        "credentials",
        "cookie",
        "dsn",
        "webhook",
    ];
    (secret.iter().any(|w| has(w)) || joined.ends_with("secret") || matches!(last, "auth" | "sig"))
        .then_some(Kind::Secret)
}
