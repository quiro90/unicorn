//! Nivel exacto: la gramática de tree-sitter arma el árbol y la consulta del lenguaje
//! (`queries/<id>.scm`) marca qué nodos son definiciones, con un vocabulario común:
//!
//! - `@definition.<tipo>` sobre el nodo completo (`fn`, `class`, `method`, `module`…);
//! - `@name` sobre su nombre, y `@scope` (opcional) sobre un calificador escrito en la
//!   propia definición (`A` en `void A::f()`);
//! - `@test` sobre una definición (el mismo nodo) que es un test;
//! - `@header` sobre imports, using y constantes de nivel superior.
//!
//! El resto (anidamiento, métodos, firma, tests por atributo) son reglas genéricas de `build.rs`.
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, OnceLock};

use tree_sitter::{Node, Parser, Query, QueryCursor, StreamingIterator};

use super::build::{self, Raw};
use super::langs::{LANGS, LangDef};
use super::{Outline, clean_name};

/// Un nodo de cabecera más largo que esto (en líneas) no entra en la cabecera.
const MAX_HEADER_NODE_LINES: usize = 12;

/// Consultas compiladas, una por fila de `LANGS` (se compilan la primera vez que se usan).
static QUERIES: LazyLock<Vec<OnceLock<Option<Query>>>> =
    LazyLock::new(|| LANGS.iter().map(|_| OnceLock::new()).collect());

pub(super) fn outline(lang: &'static LangDef, text: &str) -> Option<Outline> {
    let grammar = lang.grammar?();
    let query = compiled(lang)?;
    let mut parser = Parser::new();
    parser.set_language(&grammar).ok()?;
    let tree = parser.parse(text, None)?;
    let root = tree.root_node();
    let lines: Vec<&str> = text.lines().collect();
    let found = Found::collect(query, root, text);
    let raws = found.raws(text);
    let spans: Vec<(usize, usize)> = raws.iter().map(|r| r.span).collect();
    let defs = build::defs(lang, &lines, raws);
    let rows: Vec<(usize, usize)> = defs.iter().map(|d| (d.start, d.end)).collect();
    let headers = headers(root, &found.headers, &spans, &rows);
    let mut outline = Outline { defs, headers };
    for (_, node, id) in found.injections.values() {
        embed(&mut outline, *node, id, text);
    }
    Some(outline)
}

/// Código de otro lenguaje dentro del archivo (el `<script>` de Vue o Svelte): se analiza con
/// su gramática y sus filas se corren a las del archivo.
fn embed(into: &mut Outline, node: Node, id: &str, text: &str) {
    let Some(lang) = super::langs::by_id(id) else {
        return;
    };
    let Some(inner) = node
        .utf8_text(text.as_bytes())
        .ok()
        .and_then(|t| outline(lang, t))
    else {
        return;
    };
    let shift = node.start_position().row;
    into.defs.extend(inner.defs.into_iter().map(|mut d| {
        d.start += shift;
        d.end += shift;
        d.decl += shift;
        d
    }));
    into.headers.extend(
        inner
            .headers
            .into_iter()
            .map(|(a, b)| (a + shift, b + shift)),
    );
    // orden de documento: los padres antes que sus hijos
    into.defs
        .sort_by_key(|d| (d.start, std::cmp::Reverse(d.end)));
    into.headers.sort();
}

fn compiled(lang: &'static LangDef) -> Option<&'static Query> {
    let i = LANGS.iter().position(|l| std::ptr::eq(l, lang))?;
    QUERIES[i]
        .get_or_init(|| Query::new(&lang.grammar?(), lang.query?).ok())
        .as_ref()
}

/// Lo que marcó la consulta.
struct Found<'t> {
    /// Por nodo: (patrón, nodo, tipo, nombre, calificador). Ante dos patrones sobre el mismo
    /// nodo gana el primero de la consulta.
    defs: HashMap<usize, (usize, Node<'t>, String, Node<'t>, Option<Node<'t>>)>,
    tests: HashSet<(usize, usize)>,
    headers: Vec<Node<'t>>,
    /// Por nodo: (patrón, lenguaje). `@injection.<id>`: código de otro lenguaje.
    injections: HashMap<usize, (usize, Node<'t>, String)>,
}

impl<'t> Found<'t> {
    fn collect(query: &Query, root: Node<'t>, text: &str) -> Self {
        let names = query.capture_names();
        let mut f = Found {
            defs: HashMap::new(),
            tests: HashSet::new(),
            headers: Vec::new(),
            injections: HashMap::new(),
        };
        let mut cursor = QueryCursor::new();
        let mut matches = cursor.matches(query, root, text.as_bytes());
        while let Some(m) = matches.next() {
            let (mut def, mut name, mut scope) = (None, None, None);
            for c in m.captures() {
                match names[c.index as usize] {
                    "name" => name = name.or(Some(c.node)),
                    "scope" => scope = scope.or(Some(c.node)),
                    "test" => {
                        f.tests.insert((c.node.start_byte(), c.node.end_byte()));
                    }
                    "header" => f.headers.push(c.node),
                    other => {
                        if let Some(kind) = other.strip_prefix("definition.") {
                            def = Some((c.node, kind));
                        } else if let Some(id) = other.strip_prefix("injection.") {
                            // ante dos patrones sobre el mismo nodo gana el primero (`lang="ts"`)
                            let entry = (m.pattern_index, c.node, id.to_string());
                            f.injections
                                .entry(c.node.id())
                                .and_modify(|e| {
                                    if m.pattern_index < e.0 {
                                        *e = entry.clone();
                                    }
                                })
                                .or_insert(entry);
                        }
                    }
                }
            }
            let (Some((node, kind)), Some(name)) = (def, name) else {
                continue;
            };
            let entry = (m.pattern_index, node, kind.to_string(), name, scope);
            f.defs
                .entry(node.id())
                .and_modify(|e| {
                    if m.pattern_index < e.0 {
                        *e = entry.clone();
                    }
                })
                .or_insert(entry);
        }
        f
    }

    fn raws(&self, text: &str) -> Vec<Raw> {
        let src = text.as_bytes();
        let txt = |n: Node| n.utf8_text(src).unwrap_or("");
        self.defs
            .values()
            .filter_map(|(_, node, kind, name, scope)| {
                let name = clean_name(txt(*name));
                if name.is_empty() {
                    return None;
                }
                let span = (node.start_byte(), node.end_byte());
                Some(Raw {
                    span,
                    start: leading_start(*node),
                    end: end_row(*node),
                    name,
                    kind: kind.clone(),
                    scope: scope.map(|s| txt(s).to_string()),
                    test: self.tests.contains(&span),
                })
            })
            .collect()
    }
}

/// Primera fila del nodo ampliada con atributos y comentarios contiguos que lo preceden.
fn leading_start(node: Node) -> usize {
    let mut start = node.start_position().row;
    let mut cur = node;
    while let Some(p) = cur.prev_sibling() {
        if !(is_comment(p) || is_attribute(p)) || end_row(p) + 1 < start {
            break;
        }
        // un comentario al final de la línea del elemento anterior no es suyo
        if is_comment(p)
            && p.prev_sibling()
                .is_some_and(|pp| end_row(pp) == p.start_position().row)
        {
            break;
        }
        start = start.min(p.start_position().row);
        cur = p;
    }
    start
}

/// Última fila con contenido: hay gramáticas cuyos nodos incluyen el salto de línea final
/// (`#define`, `#include`) y terminan en la columna 0 de la fila siguiente.
fn end_row(n: Node) -> usize {
    let end = n.end_position();
    if end.column == 0 && end.row > n.start_position().row {
        end.row - 1
    } else {
        end.row
    }
}

fn is_comment(n: Node) -> bool {
    n.kind().contains("comment")
}

/// Atributo o anotación suelta antes de la definición (Rust, Dart, Python, TypeScript…).
fn is_attribute(n: Node) -> bool {
    matches!(
        n.kind(),
        "attribute_item" | "annotation" | "decorator" | "attribute" | "marker_annotation"
            // la firma de tipos de Haskell y Elm va pegada a su función
            | "signature" | "type_annotation"
    )
}

/// Agrupa en bloques las cabeceras de nivel superior contiguas, con los comentarios que
/// quedan entre ellas. Un bloque solo con comentarios no cuenta.
/// `spans`: bytes de cada definición (lo de adentro no es nivel superior); `rows`: filas de
/// las definiciones con sus comentarios previos (esos comentarios son suyos).
fn headers(
    root: Node,
    found: &[Node],
    spans: &[(usize, usize)],
    rows: &[(usize, usize)],
) -> Vec<(usize, usize)> {
    let inside_def = |n: Node| {
        spans
            .iter()
            .any(|&(s, e)| s <= n.start_byte() && n.end_byte() <= e)
    };
    let covered = |row: usize| rows.iter().any(|&(s, e)| s <= row && row <= e);
    // (inicio, fin, ¿es cabecera real?)
    let mut nodes: Vec<(usize, usize, bool)> = Vec::new();
    let mut levels: Vec<Node> = vec![root];
    for h in found.iter().filter(|h| !inside_def(**h)) {
        let (s, e) = (h.start_position().row, end_row(*h));
        // constantes enormes (tablas de traducciones, datos) no son cabecera
        if e - s < MAX_HEADER_NODE_LINES {
            nodes.push((s, e, true));
        }
        if let Some(p) = h.parent()
            && !levels.contains(&p)
        {
            levels.push(p);
        }
    }
    for level in levels {
        let mut c = level.walk();
        for k in level.named_children(&mut c) {
            if is_comment(k) && !covered(k.start_position().row) {
                nodes.push((k.start_position().row, end_row(k), false));
            }
        }
    }
    nodes.sort();
    nodes.dedup();
    let mut groups: Vec<(usize, usize, bool)> = Vec::new();
    for (s, e, real) in nodes {
        match groups.last_mut() {
            Some(g) if s <= g.1 + 2 => {
                g.1 = g.1.max(e);
                g.2 |= real;
            }
            _ => groups.push((s, e, real)),
        }
    }
    groups
        .into_iter()
        .filter(|g| g.2)
        .map(|g| (g.0, g.1))
        .collect()
}

/// Árbol de sintaxis de un archivo, para escribir y depurar consultas.
#[doc(hidden)]
pub fn debug_tree(path: &str, text: &str) -> Option<String> {
    let lang = super::lang_for(path, text)?;
    let mut parser = Parser::new();
    parser.set_language(&lang.grammar?()).ok()?;
    let tree = parser.parse(text, None)?;
    let mut out = String::new();
    dump(tree.root_node(), 0, None, &mut out);
    Some(out)
}

fn dump(n: Node, depth: usize, field: Option<&str>, out: &mut String) {
    use std::fmt::Write as _;
    let _ = writeln!(
        out,
        "{}{}{}{} [{}]",
        "  ".repeat(depth),
        field.map(|f| format!("{f}: ")).unwrap_or_default(),
        if n.is_named() { "" } else { "\"" },
        n.kind(),
        n.start_position().row + 1,
    );
    let mut c = n.walk();
    for (i, k) in n.children(&mut c).enumerate() {
        if k.is_named() || depth < 8 {
            dump(k, depth + 1, n.field_name_for_child(i as u32), out);
        }
    }
}
