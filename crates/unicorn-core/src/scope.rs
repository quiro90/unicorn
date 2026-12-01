//! Filtros por fragmento que pide quien busca: `--must`/`--not` (términos) y `--kind` (tipo).
use anyhow::{Result, bail};
use serde::Serialize;

/// Extensiones de código fuente.
const CODE_EXTS: &[&str] = &[
    "rs", "dart", "cs", "ts", "tsx", "js", "jsx", "mjs", "cjs", "py", "go", "kt", "kts", "swift",
    "java", "scala", "c", "cc", "cpp", "cxx", "h", "hh", "hpp", "m", "mm", "rb", "php", "lua",
    "sh", "ps1", "wgsl", "glsl", "hlsl", "sql", "vue", "svelte", "zig",
];

const DOCS_EXTS: &[&str] = &["md", "mdx", "rst", "txt", "adoc"];

fn ext_of(rel: &str) -> String {
    let name = rel.rsplit('/').next().unwrap_or(rel).to_lowercase();
    name.rsplit_once('.').map_or("", |(_, e)| e).to_string()
}

/// El archivo es código fuente, por extensión.
pub fn is_code_path(rel: &str) -> bool {
    CODE_EXTS.contains(&ext_of(rel).as_str())
}

/// El archivo es documentación, por extensión.
fn is_docs_path(rel: &str) -> bool {
    DOCS_EXTS.contains(&ext_of(rel).as_str())
}

/// `--must`/`--not`: términos que un fragmento tiene que tener o no puede tener. Mismas reglas
/// que COVERAGE: se compara con los tokens del contenido (identificadores completos y sus
/// partes, en minúsculas), sin `_` al borde; un término de varias palabras pide todas.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Terms {
    /// Como se escribieron (para `FILTER`).
    pub raw: Vec<String>,
    /// Por término, sus palabras normalizadas.
    words: Vec<Vec<String>>,
}

impl Terms {
    pub fn parse(values: &[String]) -> Self {
        let raw: Vec<String> = values
            .iter()
            .flat_map(|v| crate::walk::split_list(v))
            .collect();
        let words = raw
            .iter()
            .map(|t| {
                t.split_whitespace()
                    .map(|w| {
                        w.trim_matches(|c: char| !(c.is_alphanumeric() || c == '_'))
                            .trim_matches('_')
                            .to_lowercase()
                    })
                    .filter(|w| !w.is_empty())
                    .collect::<Vec<_>>()
            })
            .filter(|w| !w.is_empty())
            .collect();
        Self { raw, words }
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// Subcadenas para preseleccionar archivos (todas las palabras de todos los términos).
    pub fn literals(&self) -> Vec<String> {
        self.words.iter().flatten().cloned().collect()
    }

    fn has(words: &[String], tokens: &[&[String]]) -> bool {
        words.iter().all(|w| {
            tokens
                .iter()
                .any(|field| field.iter().any(|t| t.trim_matches('_') == w))
        })
    }

    /// Algún término está entero en los tokens.
    pub fn any_in(&self, tokens: &[&[String]]) -> bool {
        self.words.iter().any(|w| Self::has(w, tokens))
    }

    /// Todos los términos están en los tokens.
    pub fn all_in(&self, tokens: &[&[String]]) -> bool {
        self.words.iter().all(|w| Self::has(w, tokens))
    }

    /// El texto puede contener todos los términos (chequeo barato antes de fragmentar).
    pub fn maybe_all_in(&self, lower_text: &str) -> bool {
        self.words
            .iter()
            .flatten()
            .all(|w| lower_text.contains(w.as_str()))
    }
}

/// `--kind fn|type|const|doc|text`: grupos estables sobre los `kind` que emiten `syntax.rs` y
/// `chunk.rs`, que dependen del lenguaje.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum KindGroup {
    Fn,
    Type,
    Const,
    Doc,
    Text,
}

const FN_KINDS: &[&str] = &[
    "fn",
    "function",
    "func",
    "def",
    "method",
    "getter",
    "setter",
    "operator",
    "constructor",
    "property",
    "macro",
];
const TYPE_KINDS: &[&str] = &[
    "class",
    "struct",
    "enum",
    "trait",
    "interface",
    "mixin",
    "extension",
    "impl",
    "record",
    "union",
    "type",
    "mod",
    "delegate",
];
const CONST_KINDS: &[&str] = &["const", "let", "var"];

impl KindGroup {
    fn parse(s: &str) -> Result<Self> {
        Ok(match s.to_lowercase().as_str() {
            "fn" => Self::Fn,
            "type" => Self::Type,
            "const" => Self::Const,
            "doc" => Self::Doc,
            "text" => Self::Text,
            other => bail!("--kind desconocido: '{other}' (válidos: fn, type, const, doc, text)"),
        })
    }

    fn name(self) -> &'static str {
        match self {
            Self::Fn => "fn",
            Self::Type => "type",
            Self::Const => "const",
            Self::Doc => "doc",
            Self::Text => "text",
        }
    }

    /// `header` es la cabecera de un archivo: en un doc cuenta como `doc`; en código, como
    /// `const` (ahí viven los `use`/`import` y las constantes de nivel superior).
    fn matches(self, kind: Option<&str>, path: &str) -> bool {
        let in_docs = is_docs_path(path);
        match (self, kind) {
            (Self::Text, k) => k.is_none(),
            (_, None) => false,
            (Self::Fn, Some(k)) => FN_KINDS.contains(&k),
            (Self::Type, Some(k)) => TYPE_KINDS.contains(&k),
            (Self::Const, Some(k)) => CONST_KINDS.contains(&k) || (k == "header" && !in_docs),
            (Self::Doc, Some(k)) => k == "section" || (k == "header" && in_docs),
        }
    }
}

/// Grupos de `--kind` pedidos (alguno tiene que coincidir).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Kinds(pub Vec<KindGroup>);

impl Kinds {
    pub fn parse(values: &[String]) -> Result<Self> {
        let mut out = Vec::new();
        for v in values.iter().flat_map(|v| crate::walk::split_list(v)) {
            let g = KindGroup::parse(&v)?;
            if !out.contains(&g) {
                out.push(g);
            }
        }
        Ok(Self(out))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn allows(&self, kind: Option<&str>, path: &str) -> bool {
        self.0.is_empty() || self.0.iter().any(|g| g.matches(kind, path))
    }

    /// Se pidieron constantes: la búsqueda de texto arma también sus bloques.
    pub fn wants_const(&self) -> bool {
        self.0.contains(&KindGroup::Const)
    }

    /// Se pidieron tipos de código (`fn`, `type` o `const`).
    pub fn wants_code(&self) -> bool {
        self.0
            .iter()
            .any(|g| matches!(g, KindGroup::Fn | KindGroup::Type | KindGroup::Const))
    }

    pub fn describe(&self) -> Vec<String> {
        self.0.iter().map(|g| g.name().to_string()).collect()
    }
}

#[cfg(test)]
mod kind_tests {
    use super::*;

    #[test]
    fn kind_groups_cover_language_kinds() {
        let k = |v: &str| Kinds::parse(&[v.to_string()]).unwrap();
        assert!(
            k("fn").allows(Some("method"), "a.dart") && k("fn").allows(Some("getter"), "a.dart")
        );
        assert!(k("type").allows(Some("impl"), "a.rs") && !k("type").allows(Some("fn"), "a.rs"));
        assert!(
            k("const").allows(Some("const"), "a.rs") && k("const").allows(Some("header"), "a.rs")
        );
        assert!(
            !k("const").allows(Some("header"), "a.md") && k("doc").allows(Some("header"), "a.md")
        );
        assert!(k("doc").allows(Some("section"), "a.md"));
        assert!(k("text").allows(None, "a.txt") && !k("text").allows(Some("fn"), "a.rs"));
        assert!(k("fn,type").allows(Some("class"), "a.cs"));
        assert!(Kinds::parse(&["funcion".into()]).is_err());
    }
}
