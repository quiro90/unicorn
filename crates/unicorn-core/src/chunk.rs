//! Fragmentación: unidades sintácticas (tree-sitter: Rust, Dart, C#), secciones
//! Markdown y, para el resto, ventanas heurísticas alrededor de las coincidencias.
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;

use crate::model::Member;
use crate::syntax::{self, Outline, Structure};
use crate::tokenize::tokenize;

/// Tope interno de líneas por fragmento.
pub const MAX_CHUNK_LINES: usize = 120;
/// Líneas máximas que se amplía una ventana hacia arriba / abajo.
const WINDOW_REACH: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    /// 0-based, inclusivo.
    pub start: usize,
    pub end: usize,
    pub symbol: Option<String>,
    pub kind: Option<String>,
    /// Primera línea de la declaración (solo fragmentos estructurales).
    pub signature: Option<String>,
    /// Fila (0-based) de la declaración; el contenido que arranca después no la incluye.
    pub decl: usize,
    /// Marcado como test por sus nodos (atributos, anotaciones, llamadas).
    pub is_test: bool,
    /// Miembros directos si el fragmento es un contenedor entero (esquema).
    pub members: Vec<Member>,
}

impl Chunk {
    fn plain(start: usize, end: usize, symbol: Option<String>, kind: Option<String>) -> Self {
        Chunk {
            start,
            end,
            symbol,
            kind,
            signature: None,
            decl: start,
            is_test: false,
            members: Vec::new(),
        }
    }
}

/// Línea de comentario (`//`, `///`, `/* */`, `*`).
pub(crate) fn is_comment_line(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("//") || t.starts_with("/*") || t.starts_with('*')
}

pub(crate) fn is_documentation_line(c: &Chunk, row: usize, line: &str) -> bool {
    row < c.decl && is_comment_line(line)
}

/// Separa el texto de un fragmento en `(doc, cuerpo)`: `doc` son los comentarios
/// de documentación pegados sobre la declaración (antes de `c.decl`).
pub fn split_doc(c: &Chunk, lines: &[&str]) -> (String, String) {
    let (mut doc, mut body) = (Vec::new(), Vec::new());
    for (i, line) in lines.iter().enumerate().take(c.end + 1).skip(c.start) {
        if is_documentation_line(c, i, line) {
            doc.push(*line);
        } else {
            body.push(*line);
        }
    }
    (doc.join("\n"), body.join("\n"))
}

/// Constante con nombre que el esquema no trata como definición: `pub const X: u32 = 1;`,
/// `static const debounce = …;`, `const int MAX = 3;`. Captura el nombre (el último
/// identificador antes de `=` o del tipo `: T`). `final` no entra: en Dart abunda en variables
/// locales.
static CONST_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:const|static)\b[^=;(){}]*?\b([A-Za-z_]\w*)\s*(?::[^=;]*)?=[^=>]").unwrap()
});
/// Comentarios que se suben sobre una constante y líneas que se bajan hasta su `;`.
const CONST_DOC_LINES: usize = 6;
const CONST_TAIL_LINES: usize = 5;
/// Constantes vecinas que se suman a cada lado (bloques de rangos y valores por defecto).
const CONST_BLOCK_LINES: usize = 4;

static DEF_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"\b(fn|struct|enum|trait|impl|mod|class|def|function|interface|type|const|let|var|func)\b\s+([A-Za-z_]\w*)",
    )
    .unwrap()
});

/// Extensiones de código (lo que el fragmentador entiende por estructura) y de configuración.
const CODE_EXTS: &[&str] = &[
    "rs", "dart", "cs", "ts", "tsx", "js", "jsx", "mjs", "cjs", "py", "go", "kt", "kts", "swift",
    "java", "scala", "c", "cc", "cpp", "cxx", "h", "hh", "hpp", "inl", "cu", "cuh", "m", "mm",
    "metal", "rb", "php", "lua", "sh", "bash", "ps1", "psm1", "wgsl", "glsl", "hlsl", "comp",
    "vert", "frag", "sql", "vue", "svelte", "zig", "cmake", "gradle", "toml", "json", "jsonc",
    "yaml", "yml", "ini", "cfg", "conf", "xml", "csproj", "props", "proto",
];

/// El archivo es código o configuración; lo demás es texto.
pub fn is_code(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    if matches!(
        name.as_str(),
        "makefile" | "cmakelists.txt" | "dockerfile" | "justfile"
    ) {
        return true;
    }
    name.rsplit_once('.')
        .is_some_and(|(_, e)| CODE_EXTS.contains(&e))
}

/// Se fragmenta por secciones de Markdown: los `.md` y los documentos, que `content` entrega
/// convertidos a Markdown.
pub fn is_markdown(path: &str) -> bool {
    let p = path.to_lowercase();
    p.ends_with(".md") || p.ends_with(".mdx") || crate::content::office::Kind::of(&p).is_some()
}

fn indent(line: &str) -> usize {
    line.chars().take_while(|c| c.is_whitespace()).count()
}

fn blank(line: &str) -> bool {
    line.trim().is_empty()
}

/// Fragmenta un archivo de texto; `hits[i]` indica que la línea `i` coincide.
/// `terms` orienta la elección del símbolo (puede estar vacío) y `max_lines`
/// es el tope de líneas por fragmento estructural. Producción usa [`chunk_file_in`].
#[cfg(test)]
pub fn chunk_file(
    path: &str,
    text: &str,
    hits: &[bool],
    terms: &[String],
    max_lines: usize,
) -> Vec<Chunk> {
    chunk_file_in(path, text, &Structure::Parse, hits, terms, max_lines)
}

/// Como [`chunk_file`], con el esquema ya conocido o por calcular (`structure`).
pub fn chunk_file_in(
    path: &str,
    text: &str,
    structure: &Structure,
    hits: &[bool],
    terms: &[String],
    max_lines: usize,
) -> Vec<Chunk> {
    let lines: Vec<&str> = text.lines().collect();
    if is_markdown(path) {
        return markdown_chunks(&lines, hits);
    }
    if let Some(o) = structure.outline(path, text) {
        return syntax_chunks(&o, &lines, hits, terms, max_lines.max(1));
    }
    window_chunks(&lines, hits, terms)
}

fn def_chunk(d: &syntax::Def, start: usize, end: usize) -> Chunk {
    Chunk {
        start,
        end,
        symbol: Some(d.symbol.clone()),
        kind: Some(d.kind.to_string()),
        signature: Some(d.signature.clone()),
        decl: d.decl,
        is_test: d.is_test,
        members: Vec::new(),
    }
}

/// Miembros directos de la definición `parent` del esquema.
fn member_list(o: &Outline, parent: usize) -> Vec<Member> {
    o.members_of(parent)
        .map(|d| Member {
            symbol: d.symbol.clone(),
            signature: d.signature.clone(),
            lines: [d.decl as u32 + 1, d.end as u32 + 1],
        })
        .collect()
}

fn syntax_chunks(
    o: &Outline,
    lines: &[&str],
    hits: &[bool],
    terms: &[String],
    max: usize,
) -> Vec<Chunk> {
    let mut per_def: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
    let mut header_hit: BTreeSet<usize> = BTreeSet::new();
    let mut loose = vec![false; lines.len()];
    for i in (0..lines.len()).filter(|&i| hits[i]) {
        let inner = o
            .defs
            .iter()
            .enumerate()
            .filter(|(_, d)| d.start <= i && i <= d.end)
            .min_by_key(|(_, d)| d.end - d.start);
        let Some((di, d)) = inner else {
            match o.headers.iter().position(|h| h.0 <= i && i <= h.1) {
                Some(h) => {
                    header_hit.insert(h);
                }
                None => loose[i] = true,
            }
            continue;
        };
        let ranges = per_def.entry(di).or_default();
        if ranges.iter().any(|r| r.0 <= i && i <= r.1) {
            continue;
        }
        let len = d.end - d.start + 1;
        let (mut s, mut e) = if d.has_children {
            // texto propio del contenedor: el tramo contiguo que no pertenece a ningún hijo
            let covered = |r: usize| {
                o.defs.iter().enumerate().any(|(ci, c)| {
                    ci != di && c.start >= d.start && c.end <= d.end && c.start <= r && r <= c.end
                })
            };
            let (mut s, mut e) = (i, i);
            while s > d.start && !covered(s - 1) {
                s -= 1;
            }
            while e < d.end && !covered(e + 1) {
                e += 1;
            }
            (s, e)
        } else if len <= max {
            (d.start, d.end)
        } else if i < d.start + max {
            (d.start, d.start + max - 1)
        } else {
            (i.saturating_sub(max / 2).max(d.start), d.end)
        };
        if e + 1 - s > max {
            s = s.max(i.saturating_sub(max / 2));
            e = (s + max - 1).min(e);
        }
        if let Some(prev) = ranges.last() {
            s = s.max(prev.1 + 1);
        }
        while e > i && blank(lines[e]) {
            e -= 1;
        }
        if s <= e {
            ranges.push((s, e));
        }
    }
    let mut out: Vec<Chunk> = Vec::new();
    for (di, ranges) in per_def {
        for (s, e) in ranges {
            out.push(def_chunk(&o.defs[di], s, e));
        }
    }
    for h in header_hit {
        let (s, e) = o.headers[h];
        out.push(Chunk {
            start: s,
            end: e.min(s + max - 1),
            symbol: None,
            kind: Some("header".to_string()),
            signature: None,
            decl: s,
            is_test: false,
            members: Vec::new(),
        });
    }
    // coincidencias fuera de toda definición y cabecera: ventana heurística sin solapes
    if loose.iter().any(|&b| b) {
        for w in window_chunks(lines, &loose, terms) {
            if !out.iter().any(|c| c.start <= w.end && w.start <= c.end) {
                out.push(w);
            }
        }
    }
    out.sort_by_key(|c| (c.start, c.end));
    out
}

/// Score de una coincidencia exacta de símbolo con la consulta.
pub const EXACT_SYMBOL_SCORE: f32 = 1.0;

/// Similitud de un símbolo con la consulta: exacta 1.0, prefijo 0.8, tokens 0.2..0.6.
fn symbol_score(q_norm: &str, terms: &[String], name: &str, symbol: &str) -> Option<f32> {
    let norm = |s: &str| -> String {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect()
    };
    if q_norm.is_empty() {
        return None;
    }
    let (n, s) = (norm(name), norm(symbol));
    if q_norm == n || q_norm == s {
        return Some(EXACT_SYMBOL_SCORE);
    }
    if q_norm.len() >= 2 && (n.starts_with(q_norm) || s.starts_with(q_norm)) {
        return Some(0.8);
    }
    if terms.is_empty() {
        return None;
    }
    let toks = tokenize(symbol);
    let matched = terms.iter().filter(|t| toks.contains(t)).count();
    (matched > 0).then(|| 0.2 + 0.4 * matched as f32 / terms.len() as f32)
}

/// Modo `symbol`: definiciones cuyo nombre se parece a la consulta, con su puntuación.
#[cfg(test)]
pub fn symbol_chunks(
    path: &str,
    text: &str,
    query: &str,
    terms: &[String],
    max_lines: usize,
) -> Vec<(Chunk, f32)> {
    symbol_chunks_in(path, text, &Structure::Parse, query, terms, max_lines)
}

/// Como [`symbol_chunks`], con el esquema ya conocido o por calcular (`structure`).
pub fn symbol_chunks_in(
    path: &str,
    text: &str,
    structure: &Structure,
    query: &str,
    terms: &[String],
    max_lines: usize,
) -> Vec<(Chunk, f32)> {
    let q_norm: String = query
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect();
    let max = max_lines.max(1);
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    if let Some(o) = structure.outline(path, text) {
        for (i, d) in o.defs.iter().enumerate() {
            if let Some(s) = symbol_score(&q_norm, terms, &d.name, &d.symbol) {
                let mut chunk = def_chunk(d, d.start, d.end.min(d.start + max - 1));
                if s >= EXACT_SYMBOL_SCORE {
                    chunk.members = member_list(&o, i);
                }
                out.push((chunk, s));
            }
        }
        out.extend(constant_chunks(&lines, &o, &q_norm, terms));
    } else if !is_markdown(path) {
        for (i, l) in lines.iter().enumerate() {
            let Some((sym, kw)) = def_at(l, indent(l) == 0) else {
                continue;
            };
            if let Some(s) = symbol_score(&q_norm, terms, &sym, &sym) {
                let (a, b) = window_for(&lines, i);
                out.push((Chunk::plain(a, b, Some(sym), Some(kw)), s));
            }
        }
    }
    out
}

/// Bloque de una constante declarada en la línea `i`: la declaración hasta su `;`, los
/// comentarios de encima y las constantes vecinas del mismo bloque.
fn const_block(lines: &[&str], i: usize) -> (usize, usize) {
    let mut start = i;
    while start > 0 && i - start < CONST_DOC_LINES && is_comment_line(lines[start - 1]) {
        start -= 1;
    }
    let mut end = i;
    while !lines[end].contains(';') && end < i + CONST_TAIL_LINES && end + 1 < lines.len() {
        end += 1;
    }
    // constantes vecinas del mismo bloque (el resto de un rango, un valor por defecto)
    let sibling = |k: usize| is_comment_line(lines[k]) || CONST_RE.is_match(lines[k]);
    while start > 0 && i - start < CONST_DOC_LINES + CONST_BLOCK_LINES && sibling(start - 1) {
        start -= 1;
    }
    let tail = end;
    while end + 1 < lines.len() && end - tail < CONST_BLOCK_LINES && sibling(end + 1) {
        end += 1;
    }
    while end > tail && is_comment_line(lines[end]) {
        end -= 1;
    }
    (start, end)
}

/// Las constantes del archivo: `(línea de la declaración, nombre, símbolo cualificado con la
/// definición que la contiene, p. ej. `Limits.maxPalette`)`.
fn constants<'a>(
    lines: &'a [&'a str],
    o: Option<&'a Outline>,
) -> impl Iterator<Item = (usize, String, String)> + 'a {
    lines.iter().enumerate().filter_map(move |(i, line)| {
        if is_comment_line(line) || o.is_some_and(|o| o.defs.iter().any(|d| d.decl == i)) {
            return None;
        }
        let name = CONST_RE.captures(line).map(|c| c[1].to_string())?;
        let owner = o.and_then(|o| {
            o.defs
                .iter()
                .filter(|d| d.start <= i && i <= d.end)
                .min_by_key(|d| d.end - d.start)
        });
        let symbol = owner.map_or(name.clone(), |d| format!("{}.{name}", d.symbol));
        Some((i, name, symbol))
    })
}

fn const_chunk(lines: &[&str], i: usize, symbol: String) -> Chunk {
    let (start, end) = const_block(lines, i);
    let mut chunk = Chunk::plain(start, end, Some(symbol), Some("const".into()));
    chunk.decl = i;
    chunk.signature = Some(lines[i].trim().chars().take(100).collect());
    chunk
}

/// Constantes (`CONST_RE`) que se parecen a la consulta: la declaración con sus comentarios de
/// encima, cualificada con la definición que la contiene (`Limits.maxPalette`).
fn constant_chunks(
    lines: &[&str],
    o: &Outline,
    q_norm: &str,
    terms: &[String],
) -> Vec<(Chunk, f32)> {
    let mut out = Vec::new();
    for (i, name, symbol) in constants(lines, Some(o)) {
        let Some(score) = symbol_score(q_norm, terms, &name, &symbol) else {
            continue;
        };
        out.push((const_chunk(lines, i, symbol), score));
    }
    out
}

/// Constantes de nivel superior (`const`, `static`, `#define`… sin sangría ni definición que las
/// contenga) con alguna línea que coincide: cada una es su propio fragmento, con nombre y
/// comentario de documentación. Así una constante del encabezado de un archivo entra al campo de
/// nombre de BM25F y recibe el bono de definición, en vez de perderse en el fragmento
/// `(header)` sin nombre.
pub fn constant_chunks_at_hits(
    path: &str,
    text: &str,
    structure: &Structure,
    hits: &[bool],
    terms: &[String],
) -> Vec<Chunk> {
    if is_markdown(path) {
        return Vec::new();
    }
    let lines: Vec<&str> = text.lines().collect();
    let o = structure.outline(path, text);
    let mut out: Vec<Chunk> = Vec::new();
    // `TTL_SECS` no coincide con `ttl`: también cuenta un término entre las partes del nombre
    let named = |name: &str| {
        crate::tokenize::split_identifier(name)
            .iter()
            .any(|p| terms.iter().any(|t| t.eq_ignore_ascii_case(p)))
    };
    let top_level = constants(&lines, o.as_deref())
        .filter(|(i, name, symbol)| name == symbol && !lines[*i].starts_with(char::is_whitespace));
    for (i, name, symbol) in top_level {
        let (start, end) = const_block(&lines, i);
        // la coincidencia tiene que ser de esta constante (su línea, su nombre o sus comentarios
        // de encima), no de una vecina del bloque: si no, el bloque toma el nombre equivocado
        let doc_from = (0..i)
            .rev()
            .take_while(|&k| is_comment_line(lines[k]))
            .last()
            .unwrap_or(i);
        if !(hits[doc_from..=i].iter().any(|&h| h) || named(&name))
            || out.iter().any(|c| c.start == start && c.end == end)
        {
            continue;
        }
        out.push(const_chunk(&lines, i, symbol));
    }
    out
}

fn heading(line: &str) -> Option<(usize, String)> {
    let t = line.trim_start();
    if line.len() - t.len() > 3 {
        return None;
    }
    let level = t.chars().take_while(|&c| c == '#').count();
    if !(1..=6).contains(&level) {
        return None;
    }
    let rest = &t[level..];
    if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let title = rest.trim().trim_end_matches('#').trim().to_string();
    Some((level, title))
}

fn markdown_chunks(lines: &[&str], hits: &[bool]) -> Vec<Chunk> {
    // (inicio, ruta de encabezados)
    let mut sections: Vec<(usize, Option<String>)> = vec![(0, None)];
    let mut stack: Vec<(usize, String)> = Vec::new();
    let mut in_fence = false;
    for (i, l) in lines.iter().enumerate() {
        let tl = l.trim_start();
        if tl.starts_with("```") || tl.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        if let Some((level, title)) = heading(l) {
            while stack.last().is_some_and(|(lv, _)| *lv >= level) {
                stack.pop();
            }
            stack.push((level, title));
            let path = stack
                .iter()
                .map(|(_, t)| t.as_str())
                .collect::<Vec<_>>()
                .join(" > ");
            sections.push((i, Some(path)));
        }
    }
    let mut out = Vec::new();
    for (k, (start, sym)) in sections.iter().enumerate() {
        let end = sections.get(k + 1).map_or(lines.len(), |s| s.0);
        // una sección larga se parte en tramos de `MAX_CHUNK_LINES`: ninguno pierde texto
        for from in (*start..end).step_by(MAX_CHUNK_LINES) {
            let to = end.min(from + MAX_CHUNK_LINES);
            if (from..to).any(|i| hits[i]) {
                out.push(Chunk::plain(
                    from,
                    to - 1,
                    sym.clone(),
                    sym.as_ref().map(|_| "section".to_string()),
                ));
            }
        }
    }
    out
}

fn window_for(lines: &[&str], i: usize) -> (usize, usize) {
    // hacia arriba: hasta una línea no vacía de indentación 0 (incluida) o 40 líneas
    let floor = i.saturating_sub(WINDOW_REACH);
    let mut start = floor;
    let mut j = i;
    loop {
        if !blank(lines[j]) && indent(lines[j]) == 0 {
            start = j;
            break;
        }
        if j == floor {
            break;
        }
        j -= 1;
    }
    // hacia abajo: hasta una línea en blanco seguida de indentación 0, o 40 líneas
    let ceil = (i + WINDOW_REACH).min(lines.len() - 1);
    let mut end = ceil;
    for k in (i + 1)..=ceil {
        if blank(lines[k]) {
            let next_top = lines
                .get(k + 1)
                .is_some_and(|n| !blank(n) && indent(n) == 0);
            if next_top || k + 1 >= lines.len() {
                end = k - 1;
                break;
            }
        }
    }
    // no terminar en líneas en blanco
    while end > i && blank(lines[end]) {
        end -= 1;
    }
    (start, end)
}

fn window_chunks(lines: &[&str], hits: &[bool], terms: &[String]) -> Vec<Chunk> {
    if lines.is_empty() {
        return vec![];
    }
    let mut windows: Vec<(usize, usize)> = Vec::new();
    for i in (0..lines.len()).filter(|&i| hits[i]) {
        let (s, e) = window_for(lines, i);
        match windows.last_mut() {
            Some(prev) if s <= prev.1 + 1 && e.max(prev.1) - prev.0 < MAX_CHUNK_LINES => {
                prev.1 = prev.1.max(e);
            }
            Some(prev) => {
                // no se fusiona (tope): se recorta el solape para no duplicar líneas
                let s = s.max(prev.1 + 1);
                if s <= e {
                    windows.push((s, e));
                }
            }
            None => windows.push((s, e)),
        }
    }
    windows
        .into_iter()
        .map(|(s, e)| {
            let (symbol, kind) = find_symbol(lines, hits, s, e, terms);
            Chunk::plain(s, e, symbol, kind)
        })
        .collect()
}

fn def_at(line: &str, top_level: bool) -> Option<(String, String)> {
    let c = DEF_RE.captures(line)?;
    let kw = c.get(1)?.as_str();
    // `let`/`var`/`const` locales no son símbolos útiles
    if matches!(kw, "let" | "var" | "const") && !top_level {
        return None;
    }
    Some((c[2].to_string(), kw.to_string()))
}

/// Símbolo heurístico del fragmento. Primero, entre las líneas de definición
/// del fragmento, la que más términos de la consulta comparte (empate: la más
/// indentada, es decir la más específica). Si ninguna comparte términos, la
/// línea más cercana por encima de la primera coincidencia con menor
/// indentación que case la expresión de definiciones.
fn find_symbol(
    lines: &[&str],
    hits: &[bool],
    s: usize,
    e: usize,
    terms: &[String],
) -> (Option<String>, Option<String>) {
    let mut best: Option<(usize, usize, String, String)> = None; // (overlap, indent, sym, kind)
    if !terms.is_empty() {
        for l in &lines[s..=e] {
            let ind = indent(l);
            let Some((sym, kw)) = def_at(l, ind == 0) else {
                continue;
            };
            let toks = tokenize(l);
            let overlap = terms.iter().filter(|t| toks.contains(t)).count();
            if overlap == 0 {
                continue;
            }
            if best.as_ref().is_none_or(|b| (overlap, ind) > (b.0, b.1)) {
                best = Some((overlap, ind, sym, kw));
            }
        }
    }
    if let Some((_, _, sym, kw)) = best {
        return (Some(sym), Some(kw));
    }
    let first = (s..=e).find(|&i| hits[i]).unwrap_or(s);
    let mut bound = indent(lines[first]) + 1;
    for j in (0..=first).rev() {
        if blank(lines[j]) {
            continue;
        }
        let ind = indent(lines[j]);
        if ind < bound {
            if let Some((sym, kw)) = def_at(lines[j], ind == 0) {
                return (Some(sym), Some(kw));
            }
            bound = ind;
        }
        if ind == 0 {
            break;
        }
    }
    (None, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hits(text: &str, pat: &str) -> Vec<bool> {
        text.lines().map(|l| l.contains(pat)).collect()
    }

    fn chunks(path: &str, text: &str, pat: &str, terms: &[&str]) -> Vec<Chunk> {
        let terms: Vec<String> = terms.iter().map(|t| t.to_string()).collect();
        chunk_file(path, text, &hits(text, pat), &terms, 80)
    }

    #[test]
    fn markdown_sections_with_path() {
        let md = "# Título\ntexto\n## Instalación\n### Windows\nusar opacity aquí\n### Linux\notro\n## Uso\n";
        let c = chunks("README.md", md, "opacity", &[]);
        assert_eq!(c.len(), 1);
        assert_eq!(
            c[0].symbol.as_deref(),
            Some("Título > Instalación > Windows")
        );
        assert_eq!(c[0].kind.as_deref(), Some("section"));
        assert_eq!((c[0].start, c[0].end), (3, 4));
    }

    #[test]
    fn markdown_ignores_fenced_hashes() {
        let md = "# A\n```\n# no es titulo\n```\nopacity\n";
        let c = chunks("a.md", md, "opacity", &[]);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].symbol.as_deref(), Some("A"));
    }

    #[test]
    fn heuristic_window_expands_to_impl_and_names_symbol() {
        // extensión sin gramática: sigue la heurística
        let src = "struct Layer {\n    opacity: f32,\n}\n\nimpl Layer {\n    fn new() -> Self {\n        todo!()\n    }\n\n    fn set_opacity(&mut self, o: f32) {\n        self.opacity = o;\n    }\n}\n\nfn other() {}\n";
        let c = chunks("a.kt", src, "opacity", &["layer", "opacity"]);
        assert_eq!(c.len(), 2);
        assert_eq!((c[0].start, c[0].end), (0, 2));
        assert_eq!(c[0].symbol.as_deref(), Some("Layer"));
        assert_eq!((c[1].start, c[1].end), (4, 12));
        assert_eq!(c[1].symbol.as_deref(), Some("set_opacity"));
        assert_eq!(c[1].kind.as_deref(), Some("fn"));
        assert!(c[1].signature.is_none());
    }

    #[test]
    fn symbol_fallback_upwards() {
        let src = "fn run() {\n    let x = 1;\n    zzz();\n}\n";
        let c = chunks("a.kt", src, "zzz", &["zzz"]);
        assert_eq!(c[0].symbol.as_deref(), Some("run"));
        assert_eq!(c[0].start, 0);
    }

    #[test]
    fn contiguous_windows_merge() {
        let src = "fn a() {\n    x;\n    x;\n}\nfn b() {\n    x;\n}\n";
        let c = chunks("a.kt", src, "x;", &[]);
        assert_eq!(c.len(), 1);
        assert_eq!((c[0].start, c[0].end), (0, 6));
    }

    const RS: &str = "//! doc\nuse std::fs;\nconst K: u32 = 1;\n\npub struct Layer {\n    o: f32,\n}\n\nimpl Layer {\n    /// Cambia la opacidad.\n    #[inline]\n    pub fn set_opacity(&mut self, o: f32) {\n        self.o = o;\n    }\n\n    pub fn other(&self) {}\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() {\n        set_opacity();\n    }\n}\n";

    #[test]
    fn rust_method_is_the_fragment() {
        let c = chunks("a.rs", RS, "o = o", &[]);
        assert_eq!(c.len(), 1);
        // doc + atributo + función, sin el resto del impl
        assert_eq!((c[0].start, c[0].end), (9, 13));
        assert_eq!(c[0].symbol.as_deref(), Some("Layer::set_opacity"));
        assert_eq!(c[0].kind.as_deref(), Some("method"));
        assert_eq!(
            c[0].signature.as_deref(),
            Some("pub fn set_opacity(&mut self, o: f32)")
        );
        assert_eq!(c[0].decl, 11);
        assert!(!c[0].is_test);
    }

    #[test]
    fn split_doc_separates_comments_above_the_declaration() {
        let c = chunks("a.rs", RS, "o = o", &[]);
        let lines: Vec<&str> = RS.lines().collect();
        let (doc, body) = split_doc(&c[0], &lines);
        assert_eq!(doc, "    /// Cambia la opacidad.");
        assert!(
            body.starts_with("    #[inline]\n    pub fn set_opacity"),
            "{body}"
        );
        assert!(!body.contains("///"));
        // sin símbolo (decl == start) todo es cuerpo
        let plain = Chunk::plain(0, 1, None, None);
        assert_eq!(
            split_doc(&plain, &lines),
            (String::new(), "//! doc\nuse std::fs;".into())
        );
    }

    #[test]
    fn rust_container_own_text_and_leaf_struct() {
        // coincidencia en `impl Layer {`: solo el tramo propio del impl (hasta el primer hijo)
        let c = chunks("a.rs", RS, "impl Layer", &[]);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].symbol.as_deref(), Some("Layer"));
        assert_eq!(c[0].kind.as_deref(), Some("impl"));
        assert_eq!((c[0].start, c[0].end), (8, 8));
        // el struct sin hijos va entero
        let c = chunks("a.rs", RS, "o: f32,", &[]);
        assert_eq!((c[0].start, c[0].end), (4, 6));
        assert_eq!(c[0].kind.as_deref(), Some("struct"));
    }

    #[test]
    fn rust_header_chunk_and_tests_by_node() {
        let c = chunks("a.rs", RS, "const K", &[]);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].kind.as_deref(), Some("header"));
        assert_eq!((c[0].start, c[0].end), (0, 2));
        assert!(c[0].symbol.is_none());
        let c = chunks("a.rs", RS, "set_opacity();", &[]);
        assert_eq!(c[0].symbol.as_deref(), Some("tests::t"));
        assert!(c[0].is_test);
    }

    #[test]
    fn big_leaf_is_windowed_around_hit() {
        let mut src = String::from("fn big() {\n");
        for i in 0..200 {
            src.push_str(&format!("    let v{i} = {i};\n"));
        }
        src.push_str("}\n");
        let t = chunk_file("a.rs", &src, &hits(&src, "v150 "), &[], 40);
        assert_eq!(t.len(), 1);
        assert!(t[0].start > 100 && t[0].end - t[0].start < 40);
        assert!(t[0].start <= 151 && 151 <= t[0].end);
        assert_eq!(t[0].symbol.as_deref(), Some("big"));
        assert_eq!(t[0].decl, 0);
        // coincidencia al inicio: se conserva la firma en la primera línea
        let t = chunk_file("a.rs", &src, &hits(&src, "v3 "), &[], 40);
        assert_eq!((t[0].start, t[0].end), (0, 39));
    }

    const DART: &str = "import 'dart:math';\n\nclass Canvas {\n  double _zoom = 1;\n\n  @override\n  void setZoom(double v) {\n    _zoom = v;\n  }\n\n  double get zoom => _zoom;\n}\n\nvoid main() {\n  test('a', () {});\n}\n";

    #[test]
    fn symbol_route_finds_named_constants_with_their_doc() {
        let constant = |path: &str, src: &str, query: &str| {
            symbol_chunks(path, src, query, &[], 80)
                .into_iter()
                .find(|(c, _)| c.kind.as_deref() == Some("const"))
                .unwrap()
        };
        let src = "class Limits {\n  /// Colores por paleta.\n  static const int maxPalette = 256;\n  void f() {}\n}\n";
        let (c, score) = constant("a.dart", src, "maxPalette");
        assert_eq!((c.start, c.end, c.decl), (1, 2, 2));
        assert_eq!(c.symbol.as_deref(), Some("Limits.maxPalette"));
        assert_eq!(score, EXACT_SYMBOL_SCORE);
        let rs = "/// Valores por estampa.\npub const STAMP_FLOATS: usize = 20;\nfn g() { let x == 1; }\n";
        let (c, _) = constant("a.rs", rs, "STAMP_FLOATS");
        assert_eq!((c.start, c.end), (0, 1));
        // bloque: el mínimo y el máximo vienen con el valor por defecto
        let block = "/// Velocidad.\nconst minFps = 1;\nconst maxFps = 60;\nconst defaultFps = 12;\n\nvoid f() {}\n";
        let (c, _) = constant("a.dart", block, "defaultFps");
        assert_eq!((c.start, c.end, c.decl), (0, 3, 3));
    }

    #[test]
    fn header_constants_become_their_own_chunks() {
        let src = "use x;

const FILE: &str = \"m.db\";
const TTL_SECS: i64 = 30 * 60;

fn f() {
    let a = 1;
}
";
        let lines = src.lines().count();
        let c = constant_chunks_at_hits(
            "a.rs",
            src,
            &Structure::Parse,
            &vec![false; lines],
            &["ttl".to_string()],
        );
        assert_eq!(c.len(), 1, "{c:?}");
        assert_eq!(c[0].symbol.as_deref(), Some("TTL_SECS"));
        // la coincidencia de una vecina no le da el bloque a la primera constante
        let mut hits = vec![false; lines];
        hits[3] = true;
        let c = constant_chunks_at_hits("a.rs", src, &Structure::Parse, &hits, &[]);
        assert_eq!(c[0].symbol.as_deref(), Some("TTL_SECS"), "{c:?}");
    }

    #[test]
    fn dart_method_qualified_with_class() {
        let c = chunks("a.dart", DART, "_zoom = v", &[]);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].symbol.as_deref(), Some("Canvas.setZoom"));
        assert_eq!(c[0].kind.as_deref(), Some("method"));
        assert_eq!(c[0].signature.as_deref(), Some("void setZoom(double v)"));
        assert_eq!(c[0].start, 5);
        let c = chunks("a.dart", DART, "get zoom", &[]);
        assert_eq!(c[0].symbol.as_deref(), Some("Canvas.zoom"));
        assert_eq!(c[0].kind.as_deref(), Some("getter"));
        let c = chunks("a.dart", DART, "import", &[]);
        assert_eq!(c[0].kind.as_deref(), Some("header"));
        let c = chunks("a.dart", DART, "test(", &[]);
        assert_eq!(c[0].symbol.as_deref(), Some("main"));
        assert!(c[0].is_test);
    }

    const CS: &str = "using System;\nnamespace App {\n  public class Mixer {\n    private double _vol;\n\n    [Fact]\n    public void SetVolume(double v) {\n      _vol = v;\n    }\n  }\n}\n";

    #[test]
    fn csharp_method_qualified_and_test_attribute() {
        let c = chunks("a.cs", CS, "_vol = v", &[]);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].symbol.as_deref(), Some("Mixer.SetVolume"));
        assert_eq!(c[0].kind.as_deref(), Some("method"));
        assert_eq!(
            c[0].signature.as_deref(),
            Some("public void SetVolume(double v)")
        );
        assert_eq!((c[0].start, c[0].end), (5, 8));
        assert!(c[0].is_test);
        let c = chunks("a.cs", CS, "using", &[]);
        assert_eq!(c[0].kind.as_deref(), Some("header"));
    }

    #[test]
    fn symbol_mode_ranks_exact_prefix_tokens() {
        let terms = vec![
            "set_opacity".to_string(),
            "set".to_string(),
            "opacity".to_string(),
        ];
        let r = symbol_chunks("a.rs", RS, "set_opacity", &terms, 80);
        let best = r.iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        assert_eq!(best.0.symbol.as_deref(), Some("Layer::set_opacity"));
        assert_eq!(best.1, 1.0);
        let terms = vec!["set".to_string()];
        let r = symbol_chunks("a.rs", RS, "set", &terms, 80);
        assert!(
            r.iter()
                .any(|(c, s)| c.symbol.as_deref() == Some("Layer::set_opacity") && *s == 0.8)
        );
    }

    #[test]
    fn exact_container_carries_its_direct_members_only() {
        let terms = vec!["layer".to_string()];
        let r = symbol_chunks("a.rs", RS, "Layer", &terms, 80);
        let impl_chunk = r
            .iter()
            .find(|(c, s)| c.kind.as_deref() == Some("impl") && *s == EXACT_SYMBOL_SCORE)
            .map(|(c, _)| c)
            .expect("impl exacto");
        let members: Vec<(&str, [u32; 2])> = impl_chunk
            .members
            .iter()
            .map(|m| (m.symbol.as_str(), m.lines))
            .collect();
        // el rango empieza en la declaración (tras la doc y el atributo)
        assert_eq!(
            members,
            [("Layer::set_opacity", [12, 14]), ("Layer::other", [16, 16])]
        );
        // un símbolo que solo coincide por prefijo no paga el coste del esquema
        let r = symbol_chunks("a.rs", RS, "Lay", &terms, 80);
        assert!(r.iter().all(|(c, _)| c.members.is_empty()));
    }

    #[test]
    fn code_is_known_languages_and_configs() {
        assert!(is_code("src/a.rs") && is_code("ggml/x.cpp") && is_code("Cargo.toml"));
        assert!(is_code("CMakeLists.txt"));
        assert!(!is_code("README.md") && !is_code("docs/notes.txt"));
    }
}
