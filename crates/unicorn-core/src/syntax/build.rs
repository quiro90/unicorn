//! Reglas genéricas que convierten definiciones crudas (de la gramática o de la heurística)
//! en el esquema: anidamiento, símbolo cualificado, tipo, declaración, firma y tests.
//! Son las mismas para todos los lenguajes.
use std::cmp::Reverse;
use std::sync::LazyLock;

use regex::Regex;

use super::langs::LangDef;
use super::{Def, is_container, kind_in};

/// Longitud máxima de la firma (caracteres).
const MAX_SIGNATURE: usize = 100;

/// Una definición antes de ubicarla en el árbol de definiciones.
pub(super) struct Raw {
    /// Rango en bytes del nodo: decide quién contiene a quién.
    pub span: (usize, usize),
    /// Primera fila, ya ampliada con atributos y comentarios que la preceden.
    pub start: usize,
    pub end: usize,
    pub name: String,
    pub kind: String,
    /// Calificador escrito en la propia definición (`void A::f()`, `func (t *T) M()`).
    pub scope: Option<String>,
    /// La consulta o la heurística ya la marcaron como test.
    pub test: bool,
}

/// Atributos de test de los lenguajes más comunes, en las líneas de la declaración.
static TEST_MARKER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"#\[\s*(?:\w+::)*test\s*\]|cfg\(\s*test\s*\)",
        r"|[\[<]\s*(?:Test|Fact|Theory|TestMethod|TestCase|TestFixture|TestClass|DataTestMethod)\b",
        r"|@(?:Test|ParameterizedTest|RepeatedTest|TestFactory|TestTemplate)\b|@pytest\b",
    ))
    .unwrap()
});

/// Una función de nivel superior que arma una suite (`main` de Dart, archivos de mocha/jest).
static TEST_CALL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^\s*(?:test|group|testWidgets|describe|it|suite)\s*\(").unwrap()
});

/// Línea de atributo o anotación: `#[x]`, `#![x]`, `[X]`, `@x`, `@x(...)`, `<X>` (VB).
static ATTR_LINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*((#?!?\[.*\]|@[\w.]+(\(.*\))?|<[\w.]+(\(.*\))?>)\s*)+$").unwrap()
});

struct Open {
    span: (usize, usize),
    /// `None`: descartada (local), y con ella todo lo que contiene.
    idx: Option<usize>,
    /// Tipo tal como lo dio la consulta, y el que quedó (`fn` → `method`).
    raw_kind: String,
    kind: String,
    name: String,
    /// Ruta de sus hijos: la suya más su nombre.
    path: Vec<String>,
    test: bool,
}

pub(super) fn defs(lang: &LangDef, lines: &[&str], mut raws: Vec<Raw>) -> Vec<Def> {
    raws.sort_by_key(|r| (r.span.0, Reverse(r.span.1)));
    let mut out: Vec<Def> = Vec::new();
    let mut stack: Vec<Open> = Vec::new();
    for r in raws {
        while stack
            .last()
            .is_some_and(|t| !(t.span.0 <= r.span.0 && r.span.1 <= t.span.1))
        {
            stack.pop();
        }
        let parent = stack.last();
        // un envoltorio con el mismo nombre y tipo (`export class X`, `template <…> f`) ya es
        // la definición: lo de adentro se cuelga de él
        if parent.is_some_and(|p| p.idx.is_some() && p.raw_kind == r.kind && p.name == r.name) {
            continue;
        }
        if parent.is_some_and(|p| p.idx.is_none() || !is_container(&p.kind)) {
            stack.push(Open {
                span: r.span,
                idx: None,
                raw_kind: r.kind.clone(),
                kind: r.kind,
                name: r.name,
                path: Vec::new(),
                test: false,
            });
            continue;
        }
        let mut path = parent.map(|p| p.path.clone()).unwrap_or_default();
        if let Some(scope) = &r.scope {
            path.extend(
                scope
                    .split([':', '.'])
                    .filter(|s| !s.is_empty())
                    .map(super::clean_name),
            );
        }
        let kind = kind_in(&r.kind, parent.map(|p| p.kind.as_str()));
        let decl = decl_row(lines, r.start, r.end);
        let top_level = parent.is_none() && matches!(kind.as_str(), "fn" | "function");
        let is_test = parent.is_some_and(|p| p.test)
            || r.test
            || TEST_MARKER.is_match(&head(lines, r.start, decl))
            || (top_level && TEST_CALL.is_match(&body(lines, decl, r.end)));
        let symbol = if path.is_empty() {
            r.name.clone()
        } else {
            format!("{}{}{}", path.join(lang.sep), lang.sep, r.name)
        };
        if let Some(pi) = parent.and_then(|p| p.idx) {
            out[pi].has_children = true;
        }
        out.push(Def {
            start: r.start,
            end: r.end,
            decl,
            signature: signature(lines, decl),
            name: r.name.clone(),
            symbol,
            kind: kind.clone(),
            is_test,
            has_children: false,
        });
        path.push(r.name.clone());
        stack.push(Open {
            span: r.span,
            idx: Some(out.len() - 1),
            raw_kind: r.kind,
            kind,
            name: r.name,
            path,
            test: is_test,
        });
    }
    out
}

/// Primera fila que no es atributo, anotación, comentario ni vacía.
fn decl_row(lines: &[&str], start: usize, end: usize) -> usize {
    let mut decl = start;
    while decl < end && skip_line(lines.get(decl).copied().unwrap_or("")) {
        decl += 1;
    }
    decl
}

/// Atributo, anotación o comentario en cualquiera de los estilos comunes.
pub(super) fn skip_line(line: &str) -> bool {
    let t = line.trim();
    t.is_empty() || is_comment_line(t) || ATTR_LINE.is_match(t) || is_template_line(t)
}

/// Comentario de línea: `//`, `/*`, `*`, `#`, `--`, `;`, `'`, `%`, `!`, `(*`, `{ … }`, `"""`.
pub(super) fn is_comment_line(t: &str) -> bool {
    const PREFIXES: &[&str] = &[
        "//", "/*", "*", "--", ";", "'", "%", "!", "(*", "\"\"\"", "<!--", "rem ", "REM ",
    ];
    // `# texto` es comentario; `#define`, `#[attr]` y `#!` no
    let hash_comment = t.strip_prefix('#').is_some_and(|rest| {
        !rest.starts_with(|c: char| c.is_alphanumeric() || c == '[' || c == '!')
    });
    PREFIXES.iter().any(|p| t.starts_with(p))
        || hash_comment
        || (t.starts_with('{') && t.ends_with('}') && t.len() > 2)
}

/// Encabezado de plantilla o genérico en su propia línea (`template <typename T>`).
fn is_template_line(t: &str) -> bool {
    t.starts_with("template") && t.ends_with('>')
}

/// Primera línea de la declaración, sin el cuerpo, como máximo `MAX_SIGNATURE` caracteres.
fn signature(lines: &[&str], decl: usize) -> String {
    let mut s = lines.get(decl).map_or("", |l| l.trim()).to_string();
    if let Some(i) = body_brace(&s) {
        s.truncate(i);
    }
    s.trim().chars().take(MAX_SIGNATURE).collect()
}

/// La `{` que abre el cuerpo: la primera fuera de paréntesis y corchetes (en
/// `Header({ title }: Props) {` la de los parámetros no cuenta).
fn body_brace(line: &str) -> Option<usize> {
    let mut depth = 0i32;
    for (i, c) in line.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            '{' if depth <= 0 => return Some(i),
            _ => {}
        }
    }
    None
}

/// Líneas de atributos (sin comentarios) más la declaración: donde viven las marcas de test.
fn head(lines: &[&str], start: usize, decl: usize) -> String {
    rows(lines, start, decl)
        .filter(|l| !is_comment_line(l.trim()))
        .collect::<Vec<_>>()
        .join("\n")
}

fn body(lines: &[&str], from: usize, to: usize) -> String {
    rows(lines, from, to).collect::<Vec<_>>().join("\n")
}

fn rows<'a>(lines: &'a [&'a str], from: usize, to: usize) -> impl Iterator<Item = &'a str> {
    let last = lines.len().saturating_sub(1);
    lines
        .get(from.min(last)..=to.min(last))
        .unwrap_or(&[])
        .iter()
        .copied()
}
