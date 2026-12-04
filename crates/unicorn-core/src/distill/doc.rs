//! El documento que reduce `distill`, sin importar de qué formato vino: bloques (títulos,
//! párrafos, listas, tablas y código enteros) con la ruta de títulos de su sección y su ancla.
//!
//! Cada formato se convierte a Markdown (`sources::extract` para HTML; Markdown y texto pasan
//! tal cual) y de ahí a [`Doc`]: el Markdown es el formato de intercambio entre la extracción y
//! la reducción.

/// Qué es un bloque (las tablas, listas y código van enteros).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Heading,
    Paragraph,
    List,
    Table,
    Code,
}

#[derive(Debug, Clone)]
pub struct Block {
    pub kind: Kind,
    pub text: String,
    /// Títulos desde la raíz hasta la sección del bloque (`Instalación › Windows`); en un
    /// título, él mismo es el último.
    pub path: Vec<String>,
    /// Ancla de la sección: el `id` del título en la página o, sin él, su slug.
    pub anchor: Option<String>,
}

impl Block {
    /// Título de la sección donde está el bloque.
    pub fn heading(&self) -> Option<&str> {
        self.path.last().map(String::as_str)
    }
}

/// Un documento listo para reducir.
#[derive(Debug, Clone, Default)]
pub struct Doc {
    pub blocks: Vec<Block>,
}

impl Doc {
    /// Corta Markdown en bloques. `anchors` son los `id` de los títulos que trae la página
    /// (texto del título, id); los que faltan se arman con el slug del título.
    pub fn from_markdown(markdown: &str, anchors: &[(String, String)]) -> Self {
        let mut out: Vec<Block> = vec![];
        // títulos abiertos: (nivel, texto)
        let mut open: Vec<(usize, String)> = vec![];
        let mut anchor: Option<String> = None;
        let mut lines = markdown.lines();
        let mut para: Vec<&str> = vec![];
        let path = |open: &[(usize, String)]| open.iter().map(|(_, t)| t.clone()).collect();
        let flush = |para: &mut Vec<&str>,
                     out: &mut Vec<Block>,
                     path: Vec<String>,
                     anchor: &Option<String>| {
            if para.is_empty() {
                return;
            }
            out.push(Block {
                kind: kind_of(para[0]),
                text: para.join(
                    "
",
                ),
                path,
                anchor: anchor.clone(),
            });
            para.clear();
        };
        while let Some(line) = lines.next() {
            let t = line.trim_start();
            if t.starts_with("```") || t.starts_with("~~~") {
                flush(&mut para, &mut out, path(&open), &anchor);
                let fence = &t[..3];
                let mut code = vec![line];
                for l in lines.by_ref() {
                    code.push(l);
                    if l.trim_start().starts_with(fence) {
                        break;
                    }
                }
                out.push(Block {
                    kind: Kind::Code,
                    text: code.join(
                        "
",
                    ),
                    path: path(&open),
                    anchor: anchor.clone(),
                });
                continue;
            }
            if t.starts_with('#') && t.trim_start_matches('#').starts_with(' ') {
                flush(&mut para, &mut out, path(&open), &anchor);
                let level = t.len() - t.trim_start_matches('#').len();
                let title = t.trim_start_matches('#').trim().to_owned();
                open.retain(|(l, _)| *l < level);
                open.push((level, title.clone()));
                anchor = Some(
                    anchors
                        .iter()
                        .find(|(text, _)| *text == title)
                        .map_or_else(|| slug(&title), |(_, id)| id.clone()),
                );
                out.push(Block {
                    kind: Kind::Heading,
                    text: t.to_owned(),
                    path: path(&open),
                    anchor: anchor.clone(),
                });
                continue;
            }
            if t.is_empty() {
                flush(&mut para, &mut out, path(&open), &anchor);
                continue;
            }
            para.push(line);
        }
        flush(&mut para, &mut out, path(&open), &anchor);
        Self { blocks: out }
    }
}

/// Tipo de un bloque de texto por su primera línea.
fn kind_of(first: &str) -> Kind {
    let first = first.trim_start();
    if first.starts_with('|') {
        Kind::Table
    } else if first.starts_with(['-', '*', '+'])
        || first
            .split_once(". ")
            .is_some_and(|(n, _)| n.chars().all(|c| c.is_ascii_digit()))
    {
        Kind::List
    } else {
        Kind::Paragraph
    }
}

/// Ancla de un título como la arman GitHub y la mayoría de los generadores: minúsculas,
/// letras, números y guiones.
pub fn slug(title: &str) -> String {
    let mut out = String::new();
    for c in title.trim().chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            out.push(c);
        } else if (c == ' ' || c == '-' || c == '_') && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_carry_their_heading_path_and_anchor() {
        let md = "# Guide

Intro.

## Install

### On Windows

Run it.

## Usage

Use it.
";
        let doc = Doc::from_markdown(md, &[("Usage".into(), "how-to-use".into())]);
        let find = |text: &str| doc.blocks.iter().find(|b| b.text == text).unwrap();
        assert_eq!(find("Run it.").path, ["Guide", "Install", "On Windows"]);
        assert_eq!(find("Run it.").anchor.as_deref(), Some("on-windows"));
        // un título del mismo nivel cierra el anterior; el id de la página gana al slug
        assert_eq!(find("Use it.").path, ["Guide", "Usage"]);
        assert_eq!(find("Use it.").anchor.as_deref(), Some("how-to-use"));
        assert_eq!(find("Intro.").heading(), Some("Guide"));
        assert_eq!(slug("Cache-Control: no_cache!"), "cache-control-no-cache");
    }
}
