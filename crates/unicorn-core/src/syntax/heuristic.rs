//! Nivel aproximado: código de un lenguaje sin gramática usable (Vala, VBScript, COBOL, Nim…).
//! Reglas que no dependen del lenguaje:
//!
//! - **Línea de definición:** una palabra clave de definición (`function`, `sub`, `procedure`,
//!   `class`, `module`…, sin distinguir mayúsculas) seguida del nombre, o un identificador
//!   seguido de `(` que abre un bloque con `{` (`int foo(int a) {`).
//! - **Fin del bloque:** llaves balanceadas; si no hay llave, la primera línea con la misma
//!   indentación que empieza con `end` (`End Sub`, `end subroutine`, `end;`); si no, el final
//!   de la indentación (Python, F#, Nim).
//!
//! Produce el mismo `Outline` que la gramática, con las reglas genéricas de `build.rs`.
use std::sync::LazyLock;

use regex::Regex;

use super::Outline;
use super::build::{self, Raw, is_comment_line, skip_line};
use super::langs::LangDef;

/// Palabra clave de definición, con modificadores delante y `Get`/`Set` de VB detrás.
static KEYWORD_DEF: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)^\s*(?:(?:public|private|protected|internal|static|export|async|pub(?:\([^)]*\))?",
        r"|override|overrides|overridable|virtual|abstract|partial|friend|shared|final|sealed",
        r"|inline|extern|default|open|local|global|unsafe|const|readonly|declare|mustoverride",
        r"|notinheritable|notoverridable|iterator|async)\s+)*",
        r"(?P<kw>function|func|fn|def|defp|defn|sub|procedure|method|class|struct|structure",
        r"|interface|trait|enum|type|module|namespace|package|unit|program|subroutine|object",
        r"|record|impl|macro|template|property|constructor|proc|converter|actor|protocol",
        r"|extension|union)\b",
        r"(?:\s+(?:get|set|let)\b)?\s+(?P<name>[A-Za-z_][\w$]*)",
    ))
    .unwrap()
});

/// Estilo C: tipo(s) y nombre seguido de `(` (`static int *foo(`, `void A::f(`).
static CALL_DEF: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(?:[\w$:<>,*&\[\]]+\s+)+[*&]*(?P<name>[A-Za-z_~][\w$:~]*)\s*\(").unwrap()
});

/// Primera palabra de una línea que nunca es una definición estilo C.
const NOT_DEF: &[&str] = &[
    "return", "if", "while", "for", "switch", "catch", "else", "new", "throw", "case", "do",
    "using", "lock", "foreach", "delete", "sizeof", "typeof", "await", "yield", "call", "print",
    "echo", "assert", "elif", "when", "unless", "goto", "defer", "go", "raise", "until",
];

/// Primera palabra de una línea, con la indentación de la definición, que sigue su bloque
/// (Pascal: `var … begin … end;`; manejo de errores; ramas).
const CONTINUES: &[&str] = &[
    "begin", "var", "const", "label", "is", "where", "then", "do", "else", "elsif", "elseif",
    "rescue", "ensure", "catch", "finally", "except", "contains", "implicit", "declare",
];

/// Importaciones de nivel superior: la cabecera.
static IMPORT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:import|using|use|include|#include|require|from|open|uses|imports|with)\b")
        .unwrap()
});

pub(super) fn outline(lang: &LangDef, text: &str) -> Option<Outline> {
    let lines: Vec<&str> = text.lines().collect();
    let offsets = line_offsets(text);
    let raws: Vec<Raw> = (0..lines.len())
        .filter_map(|i| definition_at(&lines, &offsets, i))
        .collect();
    Some(Outline {
        defs: build::defs(lang, &lines, raws),
        headers: headers(&lines),
    })
}

/// La definición que empieza en la fila `i`, con su bloque.
fn definition_at(lines: &[&str], offsets: &[usize], i: usize) -> Option<Raw> {
    let line = lines[i];
    if is_comment_line(line.trim()) {
        return None;
    }
    let (name, kind) = def_line(lines, i)?;
    let end = block_end(lines, i);
    let (name, scope) = match name.rsplit_once("::") {
        Some((scope, name)) => (name.to_string(), Some(scope.to_string())),
        None => (name, None),
    };
    Some(Raw {
        span: (offsets[i], offsets[end] + lines[end].len()),
        start: leading_start(lines, i),
        end,
        name,
        kind: kind.to_string(),
        scope,
        test: false,
    })
}

/// Nombre y tipo general de la definición en la fila `i`, si la hay.
fn def_line(lines: &[&str], i: usize) -> Option<(String, &'static str)> {
    let line = lines[i];
    if let Some(c) = KEYWORD_DEF.captures(line) {
        let kind = general_kind(&c["kw"].to_lowercase());
        return Some((c["name"].to_string(), kind));
    }
    let c = CALL_DEF.captures(line)?;
    let first = line.split_whitespace().next()?.to_lowercase();
    if NOT_DEF.contains(&first.as_str()) || line.trim_end().ends_with(';') {
        return None;
    }
    let opens_here = line[c.get(0)?.end()..].contains('{');
    let opens_next = next_nonblank(lines, i).is_some_and(|j| lines[j].trim().starts_with('{'));
    (opens_here || opens_next).then(|| (c["name"].to_string(), "function"))
}

/// El tipo que entiende el resto de Unicorn para cada palabra clave.
fn general_kind(kw: &str) -> &'static str {
    match kw {
        "function" | "func" | "fn" | "def" | "defp" | "defn" | "sub" | "procedure"
        | "subroutine" | "proc" | "converter" => "function",
        "method" => "method",
        "class" => "class",
        "struct" | "structure" => "struct",
        "interface" | "protocol" => "interface",
        "trait" => "trait",
        "enum" => "enum",
        "type" => "type",
        "module" | "unit" => "module",
        "program" => "program",
        "package" => "package",
        "namespace" => "namespace",
        "object" => "object",
        "record" => "record",
        "impl" => "impl",
        "macro" | "template" => "macro",
        "property" => "property",
        "constructor" => "constructor",
        "actor" => "actor",
        "extension" => "extension",
        _ => "union",
    }
}

/// Última fila del bloque que abre la fila `i`.
fn block_end(lines: &[&str], i: usize) -> usize {
    match brace_start(lines, i) {
        Some((row, col)) => brace_end(lines, row, col),
        None => word_or_indent_end(lines, i),
    }
}

/// Posición de la `{` que abre el bloque: en la misma fila o al principio de la siguiente.
fn brace_start(lines: &[&str], i: usize) -> Option<(usize, usize)> {
    if let Some(col) = code_part(lines[i]).find('{') {
        return Some((i, col));
    }
    let j = next_nonblank(lines, i)?;
    lines[j]
        .trim_start()
        .starts_with('{')
        .then(|| (j, lines[j].find('{').unwrap_or(0)))
}

/// Fila donde se cierra la llave abierta en `(row, col)`; sin cierre, la última fila.
fn brace_end(lines: &[&str], row: usize, col: usize) -> usize {
    let mut depth = 0i32;
    for (j, line) in lines.iter().enumerate().skip(row) {
        let from = if j == row { col } else { 0 };
        for c in code_part(&line[from..]).chars() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return j;
                    }
                }
                _ => {}
            }
        }
    }
    lines.len() - 1
}

/// Fin por palabra (`end …` con la misma indentación) o por indentación.
fn word_or_indent_end(lines: &[&str], i: usize) -> usize {
    let base = indent(lines[i]);
    let mut last = i;
    for (j, line) in lines.iter().enumerate().skip(i + 1) {
        let t = line.trim();
        if t.is_empty() || is_comment_line(t) {
            continue;
        }
        if indent(line) > base {
            last = j;
            continue;
        }
        let first = t
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .next()
            .unwrap_or("")
            .to_lowercase();
        if first.starts_with("end") {
            return j;
        }
        if !CONTINUES.contains(&first.as_str()) {
            break;
        }
        last = j;
    }
    last
}

/// Sube sobre los comentarios y atributos pegados a la definición.
fn leading_start(lines: &[&str], i: usize) -> usize {
    let mut start = i;
    while start > 0 {
        let prev = lines[start - 1];
        if prev.trim().is_empty() || !skip_line(prev) {
            break;
        }
        start -= 1;
    }
    start
}

/// Bloques de importaciones de nivel superior (contiguos, con hasta una línea en blanco).
fn headers(lines: &[&str]) -> Vec<(usize, usize)> {
    let mut groups: Vec<(usize, usize)> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if indent(line) > 0 || !IMPORT.is_match(line.trim()) {
            continue;
        }
        match groups.last_mut() {
            Some(g) if i <= g.1 + 2 => g.1 = i,
            _ => groups.push((i, i)),
        }
    }
    groups
}

/// La línea sin strings ni comentario final, para contar llaves.
fn code_part(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut quote: Option<char> = None;
    let mut prev = '\0';
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match quote {
            Some(q) => {
                if c == q && prev != '\\' {
                    quote = None;
                }
            }
            None if c == '"' || c == '\'' || c == '`' => quote = Some(c),
            None if c == '/' && chars.peek() == Some(&'/') => break,
            None => out.push(c),
        }
        prev = c;
    }
    out
}

fn next_nonblank(lines: &[&str], i: usize) -> Option<usize> {
    (i + 1..lines.len()).find(|&j| !lines[j].trim().is_empty())
}

fn indent(line: &str) -> usize {
    line.chars()
        .take_while(|c| c.is_whitespace())
        .map(|c| if c == '\t' { 4 } else { 1 })
        .sum()
}

/// Byte donde empieza cada fila (las filas de `str::lines`, con `\n` o `\r\n`).
fn line_offsets(text: &str) -> Vec<usize> {
    let mut offsets = vec![0];
    offsets.extend(text.match_indices('\n').map(|(i, _)| i + 1));
    offsets
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::langs::by_id;

    /// `símbolo tipo inicio-fin` (filas 1-based) de cada definición.
    fn defs(text: &str) -> Vec<String> {
        // el lenguaje no importa: la heurística es la misma para todos
        let o = outline(by_id("vala").unwrap(), text).unwrap();
        o.defs
            .iter()
            .map(|d| format!("{} {} {}-{}", d.symbol, d.kind, d.start + 1, d.end + 1))
            .collect()
    }

    #[test]
    fn braces_c_style() {
        let src = "#include <x.h>\n\n// Suma.\nstatic int add(int a, int b) {\n    if (a) { return b; }\n    return a + b;\n}\n\nvoid Canvas::zoom(double v)\n{\n    z = v;\n}\n\nint x = f(1);\n";
        assert_eq!(defs(src), ["add function 3-7", "Canvas.zoom function 9-12"]);
    }

    #[test]
    fn braces_with_nesting() {
        let src = "public class Canvas : Object {\n    public void set_zoom(double v) {\n        zoom = v;\n    }\n}\n";
        assert_eq!(
            defs(src),
            ["Canvas class 1-5", "Canvas.set_zoom method 2-4"]
        );
    }

    #[test]
    fn begin_end_pascal_style() {
        let src = "procedure Reset(var X: Real);\nvar\n  i: Integer;\nbegin\n  X := 0;\nend;\n\nfunction Add(A, B: Integer): Integer;\nbegin\n  Result := A + B;\nend;\n";
        assert_eq!(defs(src), ["Reset function 1-6", "Add function 8-11"]);
    }

    #[test]
    fn end_sub_vb_style_with_class() {
        let src = "Class Factura\n    ' Total.\n    Public Function Total(x As Integer) As Integer\n        Total = x * 2\n    End Function\n\n    Private Sub Reset()\n    End Sub\nEnd Class\n";
        assert_eq!(
            defs(src),
            [
                "Factura class 1-9",
                "Factura.Total method 2-5",
                "Factura.Reset method 7-8"
            ]
        );
        let o = outline(by_id("vbscript").unwrap(), src).unwrap();
        assert_eq!(
            o.defs[1].signature,
            "Public Function Total(x As Integer) As Integer"
        );
    }

    #[test]
    fn end_keyword_fortran_style() {
        let src = "module geometry\ncontains\n  subroutine reset(x)\n    x = 0.0\n  end subroutine reset\nend module geometry\n";
        assert_eq!(
            defs(src),
            ["geometry module 1-6", "geometry.reset function 3-5"]
        );
    }

    #[test]
    fn indentation_python_style() {
        let src = "import os\n\nclass Canvas:\n    def zoom(self):\n        return 1\n\n    def reset(self):\n        pass\n\ndef add(a, b):\n    return a + b\n";
        assert_eq!(
            defs(src),
            [
                "Canvas class 3-8",
                "Canvas.zoom method 4-5",
                "Canvas.reset method 7-8",
                "add function 10-11"
            ]
        );
        let o = outline(by_id("vala").unwrap(), src).unwrap();
        assert_eq!(o.headers, [(0, 0)]);
    }

    #[test]
    fn local_functions_are_not_definitions() {
        let src = "def outer():\n    def inner():\n        pass\n    return inner\n";
        assert_eq!(defs(src), ["outer function 1-4"]);
    }

    #[test]
    fn calls_and_control_flow_are_not_definitions() {
        let src = "if (x) {\n}\nwhile (y) {\n}\nreturn f(x);\nfoo(1, 2);\n";
        assert!(defs(src).is_empty());
    }
}
