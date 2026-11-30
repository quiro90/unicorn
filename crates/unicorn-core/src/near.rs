//! `--near PATH[:LINE]`: la IA dice qué está mirando y la búsqueda prioriza lo conectado a eso.
//!
//! Sin LLM: del fragmento que contiene la línea (la definición más chica que la contiene, o una
//! ventana) se toman sus identificadores con forma de código. Entran como términos de bajo peso
//! (como los sinónimos), así aparecen candidatos que los nombran aunque la consulta no lo haga,
//! y los fragmentos de ese lugar siembran el PageRank personalizado del grafo (`related.rs`).
//! El fragmento propio no se entrega salvo que coincida con la consulta: la IA ya lo tiene.
use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, Result, bail};

use crate::syntax;
use crate::tokenize::{is_stopword, split_identifier};
use crate::walk::{display_in_cwd, to_slash};

/// Identificadores del lugar que se suman a la consulta como mucho.
const NEAR_TERMS: usize = 8;
/// Largo mínimo de un identificador del lugar para contar como enlace de otro fragmento.
pub const LINK_MIN_CHARS: usize = 6;
/// Líneas a cada lado de la línea pedida cuando no cae en ninguna definición.
const NEAR_WINDOW: usize = 20;

/// Palabras reservadas frecuentes que no sirven como términos.
const KEYWORDS: &[&str] = &[
    "self", "super", "this", "null", "true", "false", "return", "final", "const", "static", "void",
    "async", "await", "override", "class", "struct", "impl", "public", "private", "string", "bool",
    "int", "double", "float", "usize", "none", "some", "result", "option", "while", "else",
    "match", "break", "continue", "import", "export", "package", "where", "unsafe", "extern",
    "required", "late", "dynamic", "function", "value", "values",
];

#[derive(Debug, Clone, Default)]
pub struct Near {
    /// Como se pidió (`lib/state/save.dart:88`), para `FILTER`.
    pub spec: String,
    /// Ruta de salida del archivo (la misma que dan los resultados).
    pub display: String,
    /// Rango del lugar, 1-based e inclusivo.
    pub start: u32,
    pub end: u32,
    /// Términos agregados (identificadores y su forma `snake_case`), en minúsculas.
    pub terms: Vec<String>,
}

impl Near {
    /// `spec` = `PATH` o `PATH:LINE` (relativo al directorio actual o absoluto).
    pub fn load(spec: &str) -> Result<Self> {
        let (path, line) = match spec.rsplit_once(':') {
            Some((p, l))
                if !p.is_empty() && l.chars().all(|c| c.is_ascii_digit()) && !l.is_empty() =>
            {
                (p, Some(l.parse::<usize>()?))
            }
            _ => (spec, None),
        };
        let p = Path::new(path);
        if !p.is_file() {
            bail!("--near: no existe el archivo {path}");
        }
        let text = std::fs::read_to_string(p)
            .with_context(|| format!("--near: no se pudo leer {path}"))?;
        let lines: Vec<&str> = text.lines().collect();
        if lines.is_empty() {
            bail!("--near: {path} está vacío");
        }
        let (start, end) = match line {
            Some(l) if l == 0 || l > lines.len() => {
                bail!(
                    "--near: {path} tiene {} líneas, no hay línea {l}",
                    lines.len()
                )
            }
            Some(l) => span_at(&to_slash(p), &text, l - 1, lines.len()),
            None => (0, lines.len() - 1),
        };
        Ok(Self {
            spec: spec.to_string(),
            display: display_in_cwd(p),
            start: start as u32 + 1,
            end: end as u32 + 1,
            terms: identifiers(&lines[start..=end]),
        })
    }

    /// Un fragmento de `path` que se superpone al lugar.
    pub fn overlaps(&self, path: &str, start: u32, end: u32) -> bool {
        path == self.display && start <= self.end && end >= self.start
    }
}

/// La definición más chica que contiene la fila `row` (0-based) o una ventana alrededor.
fn span_at(rel: &str, text: &str, row: usize, n: usize) -> (usize, usize) {
    syntax::outline(rel, text)
        .and_then(|o| {
            o.defs
                .into_iter()
                .filter(|d| d.start <= row && row <= d.end)
                .min_by_key(|d| d.end - d.start)
                .map(|d| (d.start, d.end))
        })
        .unwrap_or((
            row.saturating_sub(NEAR_WINDOW),
            (row + NEAR_WINDOW).min(n - 1),
        ))
}

/// Identificadores con forma de código (camelCase, snake_case o largos), los más repetidos
/// primero; cada uno en minúsculas y, si tiene varias partes, también en `snake_case`, para
/// cruzar lenguajes (`paintStamps` de Dart encuentra `pe_paint_stamps` de Rust).
fn identifiers(lines: &[&str]) -> Vec<String> {
    let mut count: HashMap<String, (usize, usize)> = HashMap::new();
    let mut order = 0;
    for line in lines {
        let t = line.trim_start();
        if t.starts_with("//") || t.starts_with('#') || t.starts_with("/*") || t.starts_with('*') {
            continue;
        }
        for ident in line.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
            let ident = ident.trim_matches('_');
            let parts = split_identifier(ident);
            let code_like = parts.len() >= 2 || ident.chars().count() >= 6;
            let lower = ident.to_lowercase();
            if !code_like
                || ident.starts_with(|c: char| c.is_ascii_digit())
                || KEYWORDS.contains(&lower.as_str())
                || is_stopword(&lower)
            {
                continue;
            }
            order += 1;
            count.entry(ident.to_string()).or_insert((0, order)).0 += 1;
        }
    }
    let mut v: Vec<(String, (usize, usize))> = count.into_iter().collect();
    v.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(a.1.1.cmp(&b.1.1)));
    let mut out: Vec<String> = Vec::new();
    for (ident, _) in v.into_iter().take(NEAR_TERMS) {
        let lower = ident.to_lowercase();
        let parts = split_identifier(&ident);
        if !out.contains(&lower) {
            out.push(lower);
        }
        if parts.len() >= 2 {
            let snake = parts.join("_");
            if !out.contains(&snake) {
                out.push(snake);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_are_code_like_and_cross_language() {
        let lines = [
            "  void paintStamps(Float32List values, int count) {",
            "    final n = count * _EngineStroke._floats;",
            "    _paintStamps(p, count);",
            "  }",
        ];
        let t = identifiers(&lines);
        assert!(t.contains(&"paintstamps".to_string()), "{t:?}");
        assert!(t.contains(&"paint_stamps".to_string()), "{t:?}");
        assert!(t.contains(&"enginestroke".to_string()), "{t:?}");
        assert!(
            !t.iter()
                .any(|x| x == "void" || x == "count" || x == "values"),
            "{t:?}"
        );
    }
}
