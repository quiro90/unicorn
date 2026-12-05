//! Respuestas JSON de una API como texto: `clave: valor` por línea, `## [n]` por elemento de
//! una lista de la raíz. El lector lo escribe ([`json_lines`]) y `curl` elige los campos que
//! nombra la pregunta ([`json_fields`]).
use crate::tokenize::fold;

/// JSON ya convertido a `clave: valor` por línea (`## [n]` por elemento): solo las claves que
/// nombran `words` (palabras tal como las escribió la IA, en minúsculas). `None` si ninguna
/// clave coincide.
pub(crate) fn json_fields(text: &str, words: &[String]) -> Option<String> {
    let wanted = |key: &str| {
        let last = key.rsplit('.').next().unwrap_or(key);
        let last = last.split('[').next().unwrap_or(last);
        let (folded, whole) = (fold(last), fold(key));
        words.iter().any(|t| folded == *t || whole == *t)
    };
    let mut out = String::new();
    let mut any = false;
    for line in text.lines() {
        if line.starts_with("## [") {
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if let Some((key, _)) = line.split_once(": ")
            && wanted(key)
        {
            out.push_str(line);
            out.push('\n');
            any = true;
        }
    }
    any.then(|| {
        // sin campos elegidos, los `## [n]` sueltos sobran
        let mut cleaned = String::new();
        let lines: Vec<&str> = out.lines().collect();
        for (i, l) in lines.iter().enumerate() {
            let empty_item =
                l.starts_with("## [") && lines.get(i + 1).is_none_or(|n| n.starts_with("## ["));
            if !empty_item {
                cleaned.push_str(l);
                cleaned.push('\n');
            }
        }
        cleaned
    })
}

/// JSON a `clave: valor` por línea, sin las claves que solo hacen ruido (ids, URLs de la API).
pub(super) fn json_lines(value: &serde_json::Value, prefix: &str, out: &mut String) {
    use serde_json::Value;
    let noise = |k: &str| {
        k == "url"
            || k.ends_with("_url")
            || k == "node_id"
            || k == "gravatar_id"
            || k == "id"
            || k == "verification"
            || k == "signature"
            || k == "payload"
            || k == "site_admin"
            || k == "user_view_type"
            || k == "tree"
            || k == "parents"
            || k == "comment_count"
            || k == "reactions"
    };
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                if noise(k) || v.is_null() {
                    continue;
                }
                let key = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                json_lines(v, &key, out);
            }
        }
        Value::Array(items) => {
            for (i, v) in items.iter().enumerate() {
                if prefix.is_empty() {
                    // listas de la raíz (commits, releases): un bloque por elemento
                    out.push_str(&format!("## [{}]\n", i + 1));
                    json_lines(v, "", out);
                } else {
                    json_lines(v, &format!("{prefix}[{i}]"), out);
                }
            }
        }
        Value::String(s) if s.contains('\n') => {
            out.push_str(&format!("{prefix}:\n{s}\n"));
        }
        Value::String(s) => out.push_str(&format!("{prefix}: {s}\n")),
        other => out.push_str(&format!("{prefix}: {other}\n")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_keeps_the_named_keys() {
        let text =
            "## [1]\ntag_name: b100\nname: x\npublished_at: 2026\n## [2]\ntag_name: b99\nname: y\n";
        let out = json_fields(text, &["tag_name".into(), "published_at".into()]).unwrap();
        assert_eq!(
            out,
            "## [1]\ntag_name: b100\npublished_at: 2026\n## [2]\ntag_name: b99\n"
        );
        assert!(json_fields(text, &["nothing".into()]).is_none());
    }
}
