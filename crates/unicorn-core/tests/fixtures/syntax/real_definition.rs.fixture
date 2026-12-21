//! Dónde se declara un identificador, en cualquier lenguaje, sin parsear: un patrón por
//! línea. Lo usan la recuperación y el ranking de la salida (la definición antes que los usos).
use std::sync::LazyLock;

use regex::Regex;

use crate::query::identifier_words;
use crate::tokenize::{split_identifier, tokenize};

/// Una declaración con valor y su nombre: `const X`, `static X`, `let X`, `#define X`,
/// `option(X` / `set(X` de CMake, o un campo o variable con tipo y `= valor`.
static VALUE_DECL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"^\s*(?:(?:pub(?:\([^)]*\))?|export|public|private|protected|static|final|readonly)\s+)*",
        r"(?:const|static|let|var|val|#\s*define)\s+(?:mut\s+)?([A-Za-z_]\w*)",
        r"|^\s*(?:set|option)\s*\(\s*([A-Za-z_]\w*)",
        r"|^\s*(?:(?:static|const|constexpr|inline)\s+)*[A-Za-z_][\w:<>]*\s+([A-Za-z_]\w*)\s*=[^=]",
    ))
    .expect("regex de declaración con valor")
});

/// Regex (de una línea) que reconoce la declaración de `name`.
pub fn pattern(name: &str) -> String {
    let n = regex::escape(name);
    let mods = r"(?:(?:export|pub(?:\([\w:]+\))?|public|private|protected|internal|static|inline|async|extern|virtual|constexpr|override|final|abstract|sealed|default|unsafe|const)\s+)*";
    let callable = r"(?:fn|def|func|function|macro_rules!|typedef(?:\s+[\w:<>*&]+)*|type|mod|namespace|impl|#\s*define)";
    let types = r"(?:struct|class|enum(?:\s+class)?|union|interface|trait|record|object)";
    let ty = r"(?:[A-Za-z_][\w:<>,*&\[\]]*\s+)+[*&]*";
    [
        format!(r"^\s*{mods}{callable}\s+[*&]*(?:\w+::)*{n}\b"),
        // `struct X {`, `struct X;`, `class X : Base`, pero no `struct X * param`
        format!(r"^\s*{mods}{types}\s+{n}\s*(?:[{{:;<(]|$|\b(?:extends|implements|final|where)\b)"),
        format!(r"^\s*{mods}(?:let|var|val|const)\s+(?:mut\s+)?{n}\s*[:=]"),
        // CMake: `option(X ...)`, `set(X ...)`
        format!(r"^\s*(?:option|set|cmake_dependent_option)\s*\(\s*{n}\b"),
        format!(r"^{ty}(?:\w+::)*{n}\s*\("),
        format!(r"^\s+{ty}{n}\s*(?:=[^=]|;|\{{|\[|:)"),
        // método con sangría (`void setZoom(double v) {`): sin `;` en la línea, no es una llamada
        format!(r"^\s+{mods}{ty}{n}\s*\([^;]*$"),
        format!(r"^\s*{n}\s*(?::|=[^=>])"),
    ]
    .iter()
    .map(|p| format!("(?:{p})"))
    .collect::<Vec<_>>()
    .join("|")
}

/// Qué tan definición es un fragmento para los identificadores de la consulta.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Defines {
    #[default]
    No,
    /// Solo la declaración (un prototipo `…;` de un header).
    Declaration,
    /// La definición: con cuerpo, valor o bloque.
    Definition,
}

/// Patrones de declaración de los identificadores de una consulta.
pub struct Definitions {
    names: Vec<(String, Regex)>,
    /// Palabras de la consulta: una constante cuyo nombre está hecho de ellas
    /// (`page bytes default` → `DEFAULT_PAGE_BYTES`) también es la definición buscada.
    words: Vec<String>,
}

/// Líneas que se miran después de la declaración para ver si sigue un cuerpo o un `;`.
const BODY_LOOKAHEAD: usize = 8;

impl Definitions {
    /// Los identificadores de `text` (palabras con `_` o camelCase; de `Layer.setOpacity` o
    /// `a::b`, la última parte). Sirve también para un patrón regex: se toman sus palabras.
    pub fn of_query(text: &str) -> Self {
        let mut names: Vec<(String, Regex)> = Vec::new();
        let words = identifier_words(text).into_iter().flat_map(|w| {
            w.split(|c: char| !(c.is_alphanumeric() || c == '_'))
                .rfind(|p| is_identifier(p))
        });
        for name in words {
            if names.iter().any(|(n, _)| n == name) {
                continue;
            }
            if let Ok(re) = Regex::new(&pattern(name)) {
                names.push((name.to_owned(), re));
            }
        }
        // con identificadores en la consulta ya se sabe qué definición buscar; las palabras
        // solo cuentan en una consulta de palabras sueltas
        let words = if names.is_empty() {
            tokenize(text)
        } else {
            Vec::new()
        };
        Self { names, words }
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty() && self.words.is_empty()
    }

    /// Qué tan definición es una declaración con valor según cuántas partes de su nombre son
    /// palabras de la consulta: todas, o todas menos una si son 3 o más, la definición; 1 de 2,
    /// la declaración. Compartir un prefijo (`GGML_MAX_…`) no alcanza.
    fn value_definition(&self, line: &str) -> Defines {
        let Some(name) = VALUE_DECL
            .captures(line)
            .and_then(|c| c.iter().skip(1).flatten().next())
            .map(|m| m.as_str())
        else {
            return Defines::No;
        };
        if self.words.iter().any(|w| *w == name.to_lowercase()) {
            return Defines::Definition;
        }
        let parts: Vec<String> = split_identifier(name)
            .into_iter()
            .map(|p| p.to_lowercase())
            .collect();
        let matched = parts.iter().filter(|p| self.words.contains(p)).count();
        if matched >= 1 && matched == parts.len() || matched >= 2 && matched + 1 == parts.len() {
            Defines::Definition
        } else if matched == 1 && parts.len() == 2 {
            Defines::Declaration
        } else {
            Defines::No
        }
    }

    /// Si `lines` declara alguno de los identificadores, y si es con cuerpo.
    pub fn classify(&self, lines: &[&str]) -> Defines {
        let mut best = Defines::No;
        for (i, line) in lines.iter().enumerate() {
            for (name, re) in &self.names {
                if !line.contains(name.as_str()) || !re.is_match(line) {
                    continue;
                }
                let found = if has_body(&lines[i..]) {
                    Defines::Definition
                } else {
                    Defines::Declaration
                };
                if found == Defines::Definition {
                    return found;
                }
                best = best.max(found);
            }
            if !self.words.is_empty() {
                let found = self.value_definition(line);
                if found == Defines::Definition {
                    return found;
                }
                best = best.max(found);
            }
        }
        best
    }
}

/// Un nombre propio del código: `snake_case`/`SCREAMING_CASE` (con `_` en el medio) o
/// camelCase, de 3 caracteres o más.
fn is_identifier(word: &str) -> bool {
    let chars: Vec<char> = word.chars().collect();
    chars.len() >= 3
        && (chars[0].is_alphabetic() || chars[0] == '_')
        && (word.trim_matches('_').contains('_')
            || chars
                .windows(2)
                .any(|w| w[0].is_lowercase() && w[1].is_uppercase()))
}

/// Lo que sigue a la línea de declaración abre un cuerpo, asigna un valor o es una macro
/// o una opción, y no termina en `;` antes (un prototipo de C/C++ o una declaración suelta).
pub(crate) fn has_body(from: &[&str]) -> bool {
    let first = from[0].trim_start();
    if first.starts_with('#') || !first.contains('(') && first.contains('=') {
        return true;
    }
    for line in from.iter().take(BODY_LOOKAHEAD) {
        let code = line.split("//").next().unwrap_or_default();
        let open = code.find(['{', ':', '=']);
        let semi = code.find(';');
        match (open, semi) {
            (Some(o), Some(s)) => return o < s,
            (Some(_), None) => return true,
            (None, Some(_)) => return false,
            (None, None) => {}
        }
    }
    // Python (`def f():`), CMake (`option(X …)`), sin llaves ni `;`: cuenta como definición
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_constant_named_with_the_query_words_is_the_definition() {
        let d = Definitions::of_query("web page max bytes default");
        assert_eq!(
            d.classify(&["const DEFAULT_PAGE_BYTES: usize = 1024 * 1024;"]),
            Defines::Definition
        );
        let ttl = Definitions::of_query("search memory expire ttl");
        assert_eq!(
            ttl.classify(&["const TTL_SECS: i64 = 30 * 60;"]),
            Defines::Declaration
        );
        let k1 = Definitions::of_query("bm25 k1 b parameters");
        assert_eq!(
            k1.classify(&["pub const K1: f32 = 1.2;"]),
            Defines::Definition
        );
        // un uso no es una declaración
        assert_eq!(
            d.classify(&["    let n = read(page, max_bytes);"]),
            Defines::No
        );
    }

    #[test]
    fn a_multiline_c_definition_beats_its_header_prototype() {
        let d = Definitions::of_query("llama_decode");
        let body = [
            "int32_t llama_decode(",
            "        llama_context * ctx,",
            "          llama_batch   batch) {",
            "    return 0;",
            "}",
        ];
        assert_eq!(d.classify(&body), Defines::Definition);
        let proto = [
            "LLAMA_API int32_t llama_decode(",
            "        struct llama_context * ctx,",
            "          struct llama_batch   batch);",
        ];
        assert_eq!(d.classify(&proto), Defines::Declaration);
        let call = ["    const int ret = llama_decode(ctx, batch);"];
        assert_eq!(d.classify(&call), Defines::No);
    }

    #[test]
    fn macros_options_and_types_are_definitions() {
        let d = Definitions::of_query("GGML_MAX_DIMS ggml_tensor GGML_NATIVE");
        assert_eq!(
            d.classify(&["#define GGML_MAX_DIMS           4"]),
            Defines::Definition
        );
        assert_eq!(
            d.classify(&["    struct ggml_tensor {", "        int n;", "    };"]),
            Defines::Definition
        );
        assert_eq!(d.classify(&["option(GGML_NATIVE \"ggml: optimize the build for the current system\" ${GGML_NATIVE_DEFAULT})"]), Defines::Definition);
        assert_eq!(
            d.classify(&["    for (int i = 0; i < GGML_MAX_DIMS; ++i) {"]),
            Defines::No
        );
        assert_eq!(
            Definitions::of_query("temperature sampling").classify(&["    float temp = 0.8f;"]),
            Defines::No
        );
    }
}
