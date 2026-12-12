//! Lo que los lectores repiten al sacar datos de un JSON ajeno: nada se da por seguro.
use std::io::Result;
use std::path::Path;

use serde_json::Value;

use crate::calendar::iso_from_millis;

pub fn read_json(path: &Path) -> Result<Value> {
    Ok(serde_json::from_str(&std::fs::read_to_string(path)?)?)
}

/// La primera línea de un historial: varios agentes anotan ahí la sesión.
pub fn first_line(path: &Path) -> Option<Value> {
    use std::io::{BufRead, BufReader};
    let mut line = String::new();
    BufReader::new(std::fs::File::open(path).ok()?)
        .read_line(&mut line)
        .ok()?;
    serde_json::from_str(&line).ok()
}

pub fn non_empty_str(v: Option<&Value>) -> Option<String> {
    v.and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// Texto de un contenido: la cadena entera, o sus partes del tipo `kind` unidas.
pub fn texts(content: &Value, kind: &str) -> String {
    if let Some(s) = content.as_str() {
        return s.to_owned();
    }
    let parts: Vec<&str> = content
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p.get("type").and_then(Value::as_str) == Some(kind))
        .filter_map(|p| p.get("text").and_then(Value::as_str))
        .collect();
    parts.join("\n\n")
}

/// Fecha ISO de una línea: texto tal cual, o milisegundos (o segundos) Unix convertidos.
pub fn timestamp(v: &Value) -> String {
    [
        "/timestamp",
        "/message/timestamp",
        "/data/timestamp",
        "/createdAt",
    ]
    .iter()
    .filter_map(|p| v.pointer(p))
    .find_map(date)
    .unwrap_or_default()
}

/// Una fecha en texto, o en milisegundos (o segundos) Unix.
pub fn date(v: &Value) -> Option<String> {
    if let Some(s) = v.as_str() {
        return Some(s.to_owned());
    }
    let n = v.as_u64()?;
    // más de 10^11 solo puede ser en milisegundos (en segundos sería el año 5138)
    Some(iso_from_millis(if n > 100_000_000_000 {
        n
    } else {
        n * 1000
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn dates_in_milliseconds_become_iso() {
        assert_eq!(iso_from_millis(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(
            timestamp(&json!({"message":{"timestamp":1_796_079_736_480u64}})),
            "2026-11-30T23:02:16.480Z"
        );
        assert_eq!(
            timestamp(&json!({"createdAt":86_400})),
            "1970-01-02T00:00:00.000Z"
        );
    }
}
