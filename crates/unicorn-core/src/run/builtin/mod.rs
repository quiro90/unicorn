//! Respaldo interno: cuando la herramienta no está instalada (Windows sin `rg`, `grep`, `find` de
//! Unix, `cat`…), Unicorn responde con su propio motor, con los flags comunes. Un flag que no
//! entiende se ignora con un aviso.
use std::path::PathBuf;

use super::tool::Tool;
use crate::exclude::Exclusions;

mod files;
mod read;
mod search;

pub use files::{files, files_opaque, files_scope};
pub use read::{Slice, Target, apply_slice, converted_note, read, read_slices, split_target};
pub use search::{Written, search, search_opaque, search_scope, single_pattern, written};

/// Dónde busca el motor interno: el alcance del comando, sin lo excluido, o solo los documentos y
/// comprimidos que ya juntó un recorrido rápido.
#[derive(Clone, Copy)]
enum Reach<'a> {
    Walk(&'a Exclusions),
    Only(&'a [PathBuf]),
}

/// Qué recorre un comando: sus raíces y las reglas de ocultos, ignore y profundidad.
pub struct Scope {
    pub roots: Vec<String>,
    pub hidden: bool,
    /// Respeta `.gitignore` y `.ignore` (como `rg`).
    pub ignore: bool,
    pub max_depth: Option<usize>,
}

/// Nombre del motor en la salida y en los avisos.
fn engine(tool: Tool) -> String {
    format!("built-in {}", tool.name())
}

/// Un flag que el respaldo no entiende.
fn ignored(flag: &str, tool: Tool) -> String {
    format!("NOTE: {flag} ignored ({})", engine(tool))
}

fn parse_num(v: Option<&str>) -> Option<usize> {
    v.and_then(|v| v.trim().parse().ok())
}

/// `a,b` de PowerShell como lista.
pub fn split_ps_list(v: &str) -> Vec<String> {
    v.split(',')
        .map(|p| p.trim().trim_matches(['\'', '"']).to_owned())
        .filter(|p| !p.is_empty())
        .collect()
}

/// Regex básica de grep a la sintaxis de `regex`: `\|`, `\(`, `\)`, `\{`, `\}`, `\+`, `\?` son
/// operadores; sus formas sin barra son literales.
fn basic_to_extended(p: &str) -> String {
    let mut out = String::new();
    let mut chars = p.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some(o @ ('|' | '(' | ')' | '{' | '}' | '+' | '?')) => out.push(o),
                Some(o) => {
                    out.push('\\');
                    out.push(o);
                }
                None => out.push_str(r"\\"),
            },
            '|' | '(' | ')' | '{' | '}' | '+' | '?' => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grep_basic_regex_alternation() {
        assert_eq!(basic_to_extended(r"foo\|bar(x)"), r"foo|bar\(x\)");
        assert_eq!(basic_to_extended(r"a\.b"), r"a\.b");
    }
}
