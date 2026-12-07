//! Esquema estructural de un archivo de código: definiciones (función, método, clase,
//! módulo…) con símbolo cualificado, tipo y firma, más los bloques de cabecera
//! (imports/using + constantes de nivel superior).
//!
//! Tres niveles, del más exacto al más general:
//! - gramática de tree-sitter + consulta por lenguaje (`engine.rs`, `queries/`);
//! - heurística universal para el código sin gramática (`heuristic.rs`);
//! - sin esquema (texto, configuración): quien llama usa ventanas.
//!
//! Para agregar un lenguaje: una fila en `langs.rs` y su consulta en `queries/<id>.scm`.
use std::borrow::Cow;
use std::sync::Arc;

mod build;
mod engine;
mod heuristic;
pub mod langs;

pub use engine::debug_tree;
pub use langs::{is_code, lang_for};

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

    fn is_empty(&self) -> bool {
        self.defs.is_empty() && self.headers.is_empty()
    }
}

/// Esquema de un archivo; `None` si no es código o no hay nada útil.
pub fn outline(path: &str, text: &str) -> Option<Outline> {
    let lang = lang_for(path, text)?;
    if lang.class != langs::Class::Code {
        return None;
    }
    // si la gramática no encuentra nada (archivo roto, dialecto raro) se prueba la heurística
    engine::outline(lang, text)
        .filter(|o| !o.is_empty())
        .or_else(|| heuristic::outline(lang, text))
        .filter(|o| !o.is_empty())
}

/// Esquema de un archivo: por calcular o ya conocido (caché del índice).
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

/// Tipos que contienen métodos: una función dentro de uno de ellos es un método.
const TYPE_KINDS: &[&str] = &[
    "class",
    "struct",
    "interface",
    "trait",
    "impl",
    "enum",
    "record",
    "mixin",
    "extension",
    "object",
    "union",
    "protocol",
    "instance",
    "actor",
    "message",
    "service",
    "contract",
    "library",
];

/// Además de los tipos, lo que agrupa definiciones sin ser un tipo.
const MODULE_KINDS: &[&str] = &["mod", "module", "namespace", "package", "program", "unit"];

/// Una definición dentro de algo que no es contenedor (una función, un campo) es local
/// y no cuenta: las funciones anidadas o las clases dentro de un método.
fn is_container(kind: &str) -> bool {
    TYPE_KINDS.contains(&kind) || MODULE_KINDS.contains(&kind)
}

/// `fn`/`function` dentro de un tipo pasa a `method`.
fn kind_in(kind: &str, parent: Option<&str>) -> String {
    match parent {
        Some(p) if TYPE_KINDS.contains(&p) && matches!(kind, "fn" | "function") => {
            "method".to_string()
        }
        _ => kind.to_string(),
    }
}

/// Nombre corto: sin genéricos, punteros ni ruta (`impl<T> a::B<T>` → `B`, `&mut T` → `T`).
fn clean_name(raw: &str) -> String {
    let s = raw.trim();
    let s = s.split('<').next().unwrap_or(s);
    let s = s.rsplit("::").next().unwrap_or(s);
    s.trim_start_matches(['&', '*'])
        .trim_start_matches("mut ")
        .trim()
        .to_string()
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

    #[test]
    fn names_drop_generics_pointers_and_paths() {
        assert_eq!(clean_name("crate::wrap::Holder<T>"), "Holder");
        assert_eq!(clean_name("&mut Layer"), "Layer");
        assert_eq!(clean_name(" Canvas "), "Canvas");
    }
}
