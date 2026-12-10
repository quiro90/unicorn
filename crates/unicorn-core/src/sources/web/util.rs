//! Piezas comunes de los adaptadores: URL, texto de HTML y recorrido de JSON.
use anyhow::{Result, bail};
use scraper::Html;
use serde_json::Value;

use super::{Ctx, Hit, Reply};

/// Error de una respuesta que el adaptador no sabe leer (cambió el formato o es otra página).
pub(super) fn unknown_format() -> anyhow::Error {
    anyhow::anyhow!("unknown format")
}

/// La fuente respondió con un desafío anti-bot. Unicorn no intenta pasarlo: la fuente se
/// apaga un rato (salud) y la búsqueda sigue con las demás.
#[derive(Debug)]
pub(super) struct Blocked;

impl std::fmt::Display for Blocked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("blocked (bot check)")
    }
}

impl std::error::Error for Blocked {}

pub(super) fn is_blocked(e: &anyhow::Error) -> bool {
    e.downcast_ref::<Blocked>().is_some()
}

/// Codifica un componente de URL (todo salvo los caracteres no reservados).
pub(super) fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Inversa de [`encode`]; `+` vale espacio y un `%` mal formado queda tal cual.
pub(super) fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match (bytes[i], hex) {
            (b'%', Some(byte)) => {
                out.push(byte);
                i += 3;
            }
            (b'+', _) => {
                out.push(b' ');
                i += 1;
            }
            (byte, _) => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Texto visible de un fragmento de HTML (entidades resueltas, espacios colapsados).
/// Los snippets de las APIs traen marcas (`<span class="searchmatch">`) y entidades.
pub(super) fn plain(html: &str) -> String {
    let text: String = if html.contains(['<', '&']) {
        Html::parse_fragment(html).root_element().text().collect()
    } else {
        html.to_owned()
    };
    crate::tokenize::squeeze(&text)
}

/// Cuerpo JSON; si no lo es, el formato no es el esperado.
pub(super) fn json(body: &str) -> Result<Value> {
    serde_json::from_str(body).map_err(|_| unknown_format())
}

/// Valor en la ruta con puntos (`query.search`).
pub(super) fn at<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(value, |v, key| v.get(key))
}

/// Texto no vacío en la ruta con puntos.
pub(super) fn text_at<'a>(value: &'a Value, path: &str) -> Option<&'a str> {
    at(value, path)?.as_str().filter(|s| !s.trim().is_empty())
}

/// Respuesta JSON cuyos resultados son el arreglo de `path` y `map` convierte cada uno
/// (los que no se pueden leer se saltan). Sin ese arreglo, el formato es desconocido.
pub(super) fn json_hits(
    body: &str,
    path: &str,
    ctx: &Ctx,
    map: impl Fn(&Value) -> Option<Hit>,
) -> Result<Reply> {
    hits_at(&json(body)?, path, ctx, map)
}

/// Como [`json_hits`], sobre un JSON ya leído (para quien necesita otros campos de la raíz).
pub(super) fn hits_at(
    root: &Value,
    path: &str,
    ctx: &Ctx,
    map: impl Fn(&Value) -> Option<Hit>,
) -> Result<Reply> {
    let Some(items) = at(root, path).and_then(Value::as_array) else {
        bail!(unknown_format());
    };
    let hits = items.iter().filter_map(map).take(ctx.limit).collect();
    Ok(Reply::hits(hits))
}
