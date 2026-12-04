//! Respuestas JSON de una API (ya convertidas a `clave: valor` por línea): solo los campos que
//! nombra la pregunta.
use crate::run::fold;

/// JSON ya convertido a `clave: valor` por línea (`## [n]` por elemento): solo las claves que
/// nombran `words` (palabras tal como las escribió la IA, en minúsculas). `None` si ninguna
/// clave coincide.
pub fn json_fields(text: &str, words: &[String]) -> Option<String> {
    let terms = words;
    let wanted = |key: &str| {
        let last = key.rsplit('.').next().unwrap_or(key);
        let last = last.split('[').next().unwrap_or(last);
        let folded = fold(last);
        terms.iter().any(|t| folded == *t || fold(key) == *t)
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
