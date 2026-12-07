//! Esquema estructural con tree-sitter: definiciones (función, método, clase,
//! struct/impl, enum…) con símbolo cualificado, tipo y firma, más los bloques
//! de cabecera (imports/using + constantes de nivel superior).
//!
//! Patrón para añadir un lenguaje: una gramática (`language`) y su clasificador
//! de nodos (`classify_*`), más la entrada en `lang_for`.
use std::borrow::Cow;
use std::sync::{Arc, LazyLock};

use regex::Regex;
use tree_sitter::{Language, Node, Parser};

/// Longitud máxima de la firma (caracteres).
const MAX_SIGNATURE: usize = 100;
/// Un nodo de cabecera más largo que esto (en líneas) no entra en la cabecera.
const MAX_HEADER_NODE_LINES: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Rust,
    Dart,
    CSharp,
}

impl Lang {
    fn language(self) -> Language {
        match self {
            Lang::Rust => tree_sitter_rust::LANGUAGE.into(),
            Lang::Dart => tree_sitter_dart::LANGUAGE.into(),
            Lang::CSharp => tree_sitter_c_sharp::LANGUAGE.into(),
        }
    }

    fn sep(self) -> &'static str {
        match self {
            Lang::Rust => "::",
            _ => ".",
        }
    }
}

/// Lenguaje estructural de un archivo (por extensión).
pub fn lang_for(path: &str) -> Option<Lang> {
    let p = path.to_lowercase();
    if p.ends_with(".rs") {
        Some(Lang::Rust)
    } else if p.ends_with(".dart") {
        Some(Lang::Dart)
    } else if p.ends_with(".cs") {
        Some(Lang::CSharp)
    } else {
        None
    }
}

#[derive(Debug, Clone)]
pub struct Def {
    /// 0-based, inclusivo. Incluye atributos/anotaciones y comentarios de documentación.
    pub start: usize,
    pub end: usize,
    /// Fila de la declaración (primera línea que no es atributo ni comentario).
    pub decl: usize,
    /// Nombre corto.
    pub name: String,
    /// Símbolo cualificado (`Clase.metodo` / `Tipo::fn`).
    pub symbol: String,
    pub kind: String,
    pub signature: String,
    pub is_test: bool,
    /// Tiene definiciones hijas.
    pub has_children: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Outline {
    /// En orden de documento (los padres antes que sus hijos).
    pub defs: Vec<Def>,
    /// Bloques de cabecera: filas `(inicio, fin)` 0-based, inclusivas.
    pub headers: Vec<(usize, usize)>,
}

impl Outline {
    /// Definiciones hijas directas de `defs[parent]`: su símbolo es el del padre
    /// más un separador y su nombre, y sus líneas caen dentro de las del padre.
    pub fn members_of(&self, parent: usize) -> impl Iterator<Item = &Def> {
        let p = &self.defs[parent];
        self.defs.iter().skip(parent + 1).filter(move |d| {
            let direct = d.symbol.strip_prefix(&p.symbol).is_some_and(|rest| {
                rest.strip_prefix("::")
                    .or_else(|| rest.strip_prefix('.'))
                    .is_some_and(|name| name == d.name)
            });
            direct && p.start <= d.start && d.end <= p.end
        })
    }
}

#[derive(Debug, Clone, Default)]
struct Scope {
    path: Vec<String>,
    is_test: bool,
    in_type: bool,
}

/// Qué es un nodo de nivel de declaración.
enum Class {
    Def {
        kind: &'static str,
        name: String,
        container: bool,
        test: bool,
    },
    /// Se atraviesa sin crear definición (cuerpos, namespaces).
    Pass,
    Header,
    Other,
}

static ATTR_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*((#?!?\[.*\]|@[\w.]+(\(.*\))?)\s*)+$").unwrap());
static CS_TEST_ATTR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"\[\s*(Test|Fact|Theory|TestMethod|TestCase|TestFixture|TestClass|DataTestMethod)\b",
    )
    .unwrap()
});
static DART_TEST_CALL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(test|group|testWidgets)\s*\(").unwrap());

/// Esquema de un archivo; `None` si el lenguaje no está soportado o no hay nada útil.
pub fn outline(path: &str, text: &str) -> Option<Outline> {
    let lang = lang_for(path)?;
    let mut parser = Parser::new();
    parser.set_language(&lang.language()).ok()?;
    let tree = parser.parse(text, None)?;
    let lines: Vec<&str> = text.lines().collect();
    let mut o = Outline::default();
    let mut ctx = Ctx {
        lang,
        src: text,
        lines: &lines,
        out: &mut o,
    };
    ctx.walk_children(tree.root_node(), &Scope::default());
    ctx.find_headers(tree.root_node());
    if o.defs.is_empty() && o.headers.is_empty() {
        return None;
    }
    Some(o)
}

/// Esquema de un archivo: por calcular con tree-sitter o ya conocido (caché del índice).
#[derive(Debug, Clone)]
pub enum Structure {
    /// Se calcula al pedirlo; solo los archivos que llegan a fragmentarse lo pagan.
    Parse,
    /// Calculado antes; `None` si el archivo no tiene esquema.
    Known(Option<Arc<Outline>>),
}

impl Structure {
    /// Esquema del archivo `path` con contenido `text`.
    pub fn outline(&self, path: &str, text: &str) -> Option<Cow<'_, Outline>> {
        match self {
            Structure::Parse => outline(path, text).map(Cow::Owned),
            Structure::Known(known) => known.as_deref().map(Cow::Borrowed),
        }
    }
}

struct Ctx<'a> {
    lang: Lang,
    src: &'a str,
    lines: &'a [&'a str],
    out: &'a mut Outline,
}

fn text<'s>(n: Node, src: &'s str) -> &'s str {
    n.utf8_text(src.as_bytes()).unwrap_or("")
}

fn name_of(n: Node, src: &str) -> Option<String> {
    if let Some(f) = n.child_by_field_name("name") {
        return Some(text(f, src).to_string());
    }
    let mut c = n.walk();
    n.children(&mut c)
        .find(|k| matches!(k.kind(), "identifier" | "type_identifier"))
        .map(|k| text(k, src).to_string())
}

fn is_comment(n: Node) -> bool {
    n.kind().contains("comment")
}

impl Ctx<'_> {
    fn walk_children(&mut self, node: Node, scope: &Scope) {
        let mut cur = node.walk();
        let kids: Vec<Node> = node.named_children(&mut cur).collect();
        for k in kids {
            self.visit(k, scope);
        }
    }

    fn visit(&mut self, node: Node, scope: &Scope) {
        match self.classify(node, scope) {
            Class::Pass => self.walk_children(node, scope),
            Class::Def {
                kind,
                name,
                container,
                test,
            } => {
                let idx = self.push_def(node, scope, kind, &name, test);
                if container {
                    let mut inner = scope.clone();
                    inner.path.push(name);
                    inner.is_test = self.out.defs[idx].is_test;
                    inner.in_type = kind != "mod";
                    let before = self.out.defs.len();
                    self.walk_children(node, &inner);
                    if self.out.defs.len() > before {
                        self.out.defs[idx].has_children = true;
                    }
                }
            }
            Class::Header | Class::Other => {}
        }
    }

    /// Primera fila del nodo ampliada con atributos y comentarios contiguos que lo preceden.
    fn leading(&self, node: Node) -> (usize, Vec<String>) {
        let mut start = node.start_position().row;
        let mut attrs = Vec::new();
        let mut cur = node;
        while let Some(p) = cur.prev_sibling() {
            let attached =
                is_comment(p) || p.kind() == "attribute_item" || p.kind() == "annotation";
            if !attached || p.end_position().row + 1 < start {
                break;
            }
            // un comentario al final de la línea del elemento anterior no es suyo
            if let Some(pp) = p.prev_sibling()
                && pp.end_position().row == p.start_position().row
                && is_comment(p)
            {
                break;
            }
            if p.kind() == "attribute_item" {
                attrs.push(text(p, self.src).to_string());
            }
            start = start.min(p.start_position().row);
            cur = p;
        }
        (start, attrs)
    }

    fn push_def(
        &mut self,
        node: Node,
        scope: &Scope,
        kind: &'static str,
        name: &str,
        test: bool,
    ) -> usize {
        let (start, attrs) = self.leading(node);
        let end = node.end_position().row;
        let mut decl = start;
        while decl < end && self.skip_line(decl) {
            decl += 1;
        }
        let mut signature = self.lines.get(decl).map_or("", |l| l.trim()).to_string();
        if let Some(i) = signature.find('{') {
            signature.truncate(i);
        }
        let signature: String = signature.trim().chars().take(MAX_SIGNATURE).collect();
        let attr_test = attrs.iter().any(|a| {
            let a = a.replace(' ', "");
            a.contains("cfg(test)") || a == "#[test]" || a.ends_with("::test]")
        });
        let head: String = self.lines[start.min(self.lines.len().saturating_sub(1))
            ..=decl.min(self.lines.len().saturating_sub(1))]
            .join("\n");
        let cs_test = self.lang == Lang::CSharp && CS_TEST_ATTR.is_match(&head);
        let symbol = if scope.path.is_empty() {
            name.to_string()
        } else {
            format!(
                "{}{}{}",
                scope.path.join(self.lang.sep()),
                self.lang.sep(),
                name
            )
        };
        self.out.defs.push(Def {
            start,
            end,
            decl,
            name: name.to_string(),
            symbol,
            kind: kind.to_string(),
            signature,
            is_test: scope.is_test || test || attr_test || cs_test,
            has_children: false,
        });
        self.out.defs.len() - 1
    }

    /// Línea de atributo, anotación o comentario (no es la declaración).
    fn skip_line(&self, row: usize) -> bool {
        let t = self.lines.get(row).map_or("", |l| l.trim());
        t.is_empty()
            || t.starts_with("//")
            || t.starts_with("/*")
            || t.starts_with('*')
            || ATTR_LINE.is_match(t)
    }

    fn classify(&self, node: Node, scope: &Scope) -> Class {
        match self.lang {
            Lang::Rust => self.classify_rust(node, scope),
            Lang::CSharp => self.classify_csharp(node, scope),
            Lang::Dart => self.classify_dart(node, scope),
        }
    }

    fn def(&self, kind: &'static str, name: Option<String>, container: bool) -> Class {
        match name {
            Some(name) if !name.is_empty() => Class::Def {
                kind,
                name,
                container,
                test: false,
            },
            _ => Class::Other,
        }
    }

    fn classify_rust(&self, node: Node, scope: &Scope) -> Class {
        let src = self.src;
        match node.kind() {
            "function_item" | "function_signature_item" => {
                let kind = if scope.in_type { "method" } else { "fn" };
                self.def(kind, name_of(node, src), false)
            }
            "struct_item" => self.def("struct", name_of(node, src), false),
            "union_item" => self.def("union", name_of(node, src), false),
            "enum_item" => self.def("enum", name_of(node, src), false),
            "macro_definition" => self.def("macro", name_of(node, src), false),
            "trait_item" => self.def("trait", name_of(node, src), true),
            "impl_item" => {
                let name = node.child_by_field_name("type").map(|t| {
                    let s = text(t, src);
                    let s = s.split('<').next().unwrap_or(s);
                    let s = s.rsplit("::").next().unwrap_or(s);
                    s.trim_start_matches(['&', '*'])
                        .trim_start_matches("mut ")
                        .trim()
                        .to_string()
                });
                self.def("impl", name, true)
            }
            "mod_item" => {
                if node.child_by_field_name("body").is_some() {
                    self.def("mod", name_of(node, src), true)
                } else {
                    Class::Header
                }
            }
            "declaration_list" => Class::Pass,
            "use_declaration"
            | "const_item"
            | "static_item"
            | "extern_crate_declaration"
            | "type_item"
            | "inner_attribute_item" => Class::Header,
            _ => Class::Other,
        }
    }

    fn classify_csharp(&self, node: Node, scope: &Scope) -> Class {
        let src = self.src;
        let named =
            |kind: &'static str, container: bool| self.def(kind, name_of(node, src), container);
        match node.kind() {
            "namespace_declaration" | "file_scoped_namespace_declaration" | "declaration_list" => {
                Class::Pass
            }
            "class_declaration" => named("class", true),
            "struct_declaration" => named("struct", true),
            "interface_declaration" => named("interface", true),
            "record_declaration" | "record_struct_declaration" => named("record", true),
            "enum_declaration" => named("enum", false),
            "method_declaration" => named("method", false),
            "constructor_declaration" => named("constructor", false),
            "property_declaration" => named("property", false),
            "delegate_declaration" => named("delegate", false),
            "using_directive" | "extern_alias_directive" => Class::Header,
            "field_declaration" if !scope.in_type => Class::Header,
            _ => Class::Other,
        }
    }

    fn classify_dart(&self, node: Node, scope: &Scope) -> Class {
        let src = self.src;
        let named =
            |kind: &'static str, container: bool| self.def(kind, name_of(node, src), container);
        match node.kind() {
            "class_declaration" | "class_definition" => named("class", true),
            "mixin_declaration" => named("mixin", true),
            "extension_declaration" => {
                let n = name_of(node, src).unwrap_or_else(|| "extension".to_string());
                self.def("extension", Some(n), true)
            }
            "extension_type_declaration" => named("class", true),
            "enum_declaration" => self.def("enum", name_of(node, src), true),
            "class_body" | "extension_body" | "enum_body" => Class::Pass,
            "function_declaration" => {
                let name = self.dart_sig(node).map(|(_, n)| n);
                let test =
                    name.as_deref() == Some("main") && DART_TEST_CALL.is_match(text(node, src));
                match name {
                    Some(n) => Class::Def {
                        kind: "function",
                        name: n,
                        container: false,
                        test,
                    },
                    None => Class::Other,
                }
            }
            "member_declaration" | "method_declaration" => match self.dart_sig(node) {
                Some((kind, n)) => {
                    let kind = match kind {
                        "function_signature" => "method",
                        "getter_signature" => "getter",
                        "setter_signature" => "setter",
                        "operator_signature" => "operator",
                        _ => "constructor",
                    };
                    Class::Def {
                        kind,
                        name: n,
                        container: false,
                        test: false,
                    }
                }
                None => Class::Other,
            },
            "import_or_export"
            | "library_name"
            | "part_directive"
            | "part_of_directive"
            | "top_level_variable_declaration"
            | "library_import"
            | "library_export" => {
                if scope.in_type {
                    Class::Other
                } else {
                    Class::Header
                }
            }
            _ => Class::Other,
        }
    }

    /// Primer nodo `*_signature` de una declaración (sin entrar en el cuerpo) y su nombre.
    fn dart_sig(&self, node: Node) -> Option<(&'static str, String)> {
        const SIGS: &[&str] = &[
            "function_signature",
            "getter_signature",
            "setter_signature",
            "operator_signature",
            "constructor_signature",
            "factory_constructor_signature",
            "redirecting_factory_constructor_signature",
            "constant_constructor_signature",
        ];
        let mut stack = vec![node];
        while let Some(n) = stack.pop() {
            if let Some(k) = SIGS.iter().find(|k| **k == n.kind()) {
                let mut c = n.walk();
                let name = n
                    .children(&mut c)
                    .filter(|x| x.kind() == "identifier")
                    .last()
                    .map(|x| text(x, self.src).to_string())?;
                return Some((k, name));
            }
            if matches!(n.kind(), "function_body" | "block") {
                continue;
            }
            let mut c = n.walk();
            let kids: Vec<Node> = n.named_children(&mut c).collect();
            stack.extend(kids.into_iter().rev());
        }
        None
    }

    /// Agrupa los nodos de cabecera contiguos de nivel superior.
    fn find_headers(&mut self, root: Node) {
        let mut kids: Vec<Node> = Vec::new();
        self.collect_top(root, &mut kids);
        let covered =
            |row: usize, defs: &[Def]| defs.iter().any(|d| d.start <= row && row <= d.end);
        // (inicio, fin, ¿contiene algo que no sea comentario?)
        let mut groups: Vec<(usize, usize, bool)> = Vec::new();
        for k in kids {
            let (s, e) = (k.start_position().row, k.end_position().row);
            // constantes enormes (tablas de traducciones, datos) no son cabecera
            let real = !is_comment(k)
                && e - s < MAX_HEADER_NODE_LINES
                && matches!(self.classify(k, &Scope::default()), Class::Header);
            if !real && (!is_comment(k) || covered(s, &self.out.defs)) {
                continue;
            }
            match groups.last_mut() {
                Some(g) if s <= g.1 + 2 => {
                    g.1 = g.1.max(e);
                    g.2 |= real;
                }
                _ => groups.push((s, e, real)),
            }
        }
        // solo cuentan los grupos con algún nodo real (no solo comentarios)
        self.out.headers = groups
            .into_iter()
            .filter(|g| g.2)
            .map(|g| (g.0, g.1))
            .collect();
    }

    /// Hijos de nivel superior (atravesando namespaces C# y `import_or_export` envolventes).
    fn collect_top<'t>(&self, node: Node<'t>, out: &mut Vec<Node<'t>>) {
        let mut c = node.walk();
        for k in node.named_children(&mut c) {
            if matches!(
                k.kind(),
                "namespace_declaration" | "file_scoped_namespace_declaration"
            ) {
                let mut c2 = k.walk();
                for kk in k.named_children(&mut c2) {
                    if kk.kind() == "declaration_list" {
                        self.collect_top(kk, out);
                    } else {
                        out.push(kk);
                    }
                }
            } else {
                out.push(k);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn members_are_the_direct_children_of_a_container() {
        let src = "mod m {\n    pub struct S;\n    impl S {\n        fn a(&self) {}\n        fn b(&self) {}\n    }\n}\n";
        let o = outline("a.rs", src).unwrap();
        let at = |symbol: &str, kind: &str| {
            o.defs
                .iter()
                .position(|d| d.symbol == symbol && d.kind == kind)
                .unwrap_or_else(|| panic!("{symbol}"))
        };
        let names = |parent: usize| -> Vec<&str> {
            o.members_of(parent).map(|d| d.symbol.as_str()).collect()
        };
        assert_eq!(names(at("m::S", "impl")), ["m::S::a", "m::S::b"]);
        // el módulo solo ve sus hijos directos, no los métodos del impl
        assert_eq!(names(at("m", "mod")), ["m::S", "m::S"]);
        assert!(names(at("m::S::a", "method")).is_empty());
    }
}
