//! Cuándo un valor parece un secreto y cuándo es código, una ruta, una referencia o una palabra
//! común. Lo comparten las asignaciones y las frases.
use std::sync::LazyLock;

use regex::Regex;

use super::entropy::UUID;

/// Letras mínimas de un secreto: con menos, casi todo es una palabra o un número suelto.
pub(super) const MIN_SECRET: usize = 6;

/// Tipos de los lenguajes comunes: `password: string` declara un campo, no da su valor.
const TYPES: &[&str] = &[
    "string",
    "number",
    "integer",
    "boolean",
    "object",
    "unknown",
    "varchar",
    "pathbuf",
    "buffer",
    "symbol",
    "optional",
    "nullable",
    "secretstr",
    "required",
];

/// `tipo<…>`, `modulo::nombre`, `llamada(`, `&referencia`: expresiones, no valores.
static EXPRESSION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:&+(?:mut\s+)?[A-Za-z_]|[A-Za-z_][\w.]*!?\(|[A-Za-z_]\w*<[A-Za-z(&]|[A-Za-z_]\w*::|[=:(>|])")
        .unwrap()
});

/// `config.api_key`: acceso a un campo.
static FIELD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z_]\w*(?:\??\.[A-Za-z_]\w*)+$").unwrap());

/// Objetos de los que se lee configuración: con uno adelante es un campo aunque lleve números.
static CONFIG_FIELD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:process|config|cfg|env|self|this|os|settings|args|options|opts|secrets)\.")
        .unwrap()
});

/// Versiones, fechas, horas y rangos: `v0.5.16`, `2026-12-14`.
static VERSION_OR_DATE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[vV]?\d+(?:[.:/_-]\d+)+(?:T[\d:.Z+-]*)?$").unwrap());

/// Nombres técnicos con números: hablar de ellos junto a «token» o «clave» es lo normal.
static TECHNICAL_NAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)^(?:(?:sha|xxh)-?\d+(?:-\d+)?|md5|base-?\d+(?:url)?|utf-?\d+|aes-?\d+(?:-?\w+)*|rsa-?\d+|[hre]s\d{3}",
        r"|ed25519|x25519|argon2\w*|bcrypt\w*|oauth-?\d[\w.]*|http-?\d|jwt\d*|python\d*|sqlite\d*",
        r"|win\d+|gpt-?\w*|llama-?\w*|gemma-?\w*)$",
    ))
    .unwrap()
});

/// `user_id_2`, `paso-3`: nombres de código o de pasos.
static IDENTIFIER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z][a-z0-9]*(?:[_-][a-z0-9]+)+$").unwrap());

static EMAIL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[\w.+-]+@[\w-]+(?:\.[\w-]+)+$").unwrap());

/// Vacío, ya tapado, un ejemplo o una referencia a otro lado: no hay nada que ocultar.
pub(super) fn is_nothing(val: &str) -> bool {
    val.is_empty() || val.contains("<hidden") || is_placeholder(val) || is_reference(val)
}

fn is_placeholder(val: &str) -> bool {
    const WORDS: &[&str] = &[
        "true",
        "false",
        "null",
        "none",
        "undefined",
        "empty",
        "changeme",
        "placeholder",
        "example",
        "test",
        "dummy",
        "your_api_key",
        "your-api-key",
    ];
    if WORDS.iter().any(|w| val.eq_ignore_ascii_case(w)) {
        return true;
    }
    let wrapped = |open: char, close: char| val.starts_with(open) && val.ends_with(close);
    let repeated = |c: u8| val.len() >= 3 && val.bytes().all(|b| b.eq_ignore_ascii_case(&c));
    wrapped('<', '>') || wrapped('[', ']') || b"*x.".iter().copied().any(repeated)
}

/// `$VAR`, `${VAR}`, `$(…)`, `$env:VAR`, `%VAR%`. Una contraseña puede empezar con `$`: si lleva
/// números entre minúsculas (`$uper5ecret`) no es el nombre de una variable.
fn is_reference(val: &str) -> bool {
    if val.len() > 2 && val.starts_with('%') && val.ends_with('%') {
        return true;
    }
    let Some(name) = val.strip_prefix('$') else {
        return false;
    };
    if name.starts_with(['{', '(']) || name.to_ascii_lowercase().starts_with("env:") {
        return true;
    }
    let is_name = name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    let digits = name.bytes().any(|b| b.is_ascii_digit());
    let lower = name.bytes().any(|b| b.is_ascii_lowercase());
    is_name && !(digits && lower)
}

/// Una URL sin contraseña (las que tenían ya se censuraron) o una ruta de archivo.
pub(super) fn is_path_or_url(val: &str) -> bool {
    let lower = val.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return !val.contains('@');
    }
    let drive =
        val.as_bytes().get(1) == Some(&b':') && matches!(val.as_bytes().get(2), Some(b'\\' | b'/'));
    if drive || ["./", "../", "~/", "/"].iter().any(|p| val.starts_with(p)) {
        return true;
    }
    is_relative_path(val)
}

/// `src/main.rs`, `utf-8/base64`: con extensión al final o hecha de palabras en minúsculas. Un
/// secreto en base64 también lleva `/`, pero mezcla mayúsculas y números.
fn is_relative_path(val: &str) -> bool {
    if !val.contains(['/', '\\']) {
        return false;
    }
    let has_extension = val.rsplit(['/', '\\']).next().is_some_and(|name| {
        name.rsplit_once('.').is_some_and(|(stem, ext)| {
            !stem.is_empty()
                && (1..=5).contains(&ext.len())
                && ext.bytes().all(|b| b.is_ascii_alphanumeric())
        })
    });
    has_extension
        || val.bytes().all(|b| {
            !b.is_ascii_uppercase() && (b.is_ascii_alphanumeric() || b"/\\-_.".contains(&b))
        })
}

/// Un tipo, una llamada o un campo: el texto habla del código, no da el valor.
pub(super) fn is_code(val: &str) -> bool {
    let bare = val.trim_end_matches([')', ';', ',', '?']);
    TYPES.iter().any(|t| bare.eq_ignore_ascii_case(t))
        || EXPRESSION.is_match(val)
        || (FIELD.is_match(bare)
            && (CONFIG_FIELD.is_match(bare) || !bare.bytes().any(|b| b.is_ascii_digit())))
}

/// `user_id_2`, un UUID o un hash (corto de Git, MD5, SHA-1 o SHA-256): identifican algo, no lo protegen.
pub(super) fn is_identifier(val: &str) -> bool {
    IDENTIFIER.is_match(val)
        || UUID.is_match(val)
        || (matches!(val.len(), 7..=10 | 32 | 40 | 64)
            && val.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Letras mezcladas con números o símbolos, como una clave y no como una palabra.
pub(super) fn has_secret_shape(val: &str) -> bool {
    let letters = val.chars().any(char::is_alphabetic);
    let digits = val.bytes().any(|b| b.is_ascii_digit());
    let symbols = val.contains(['!', '@', '#', '$', '^', '&', '~', '%']);
    val.chars().count() >= MIN_SECRET
        && letters
        && (digits || symbols)
        && !VERSION_OR_DATE.is_match(val)
        && !TECHNICAL_NAME.is_match(val)
        && !EMAIL.is_match(val)
}

pub(super) fn is_number(val: &str) -> bool {
    val.len() >= MIN_SECRET && val.bytes().all(|b| b.is_ascii_digit())
}

pub(super) fn is_pin(val: &str) -> bool {
    (4..=8).contains(&val.len()) && val.bytes().all(|b| b.is_ascii_digit())
}
