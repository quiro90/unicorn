//! Word (`word/document.xml`): párrafos, títulos por estilo, listas y tablas.
use std::collections::HashMap;

use anyhow::{Result, bail};

use super::xml::{self, Ev};
use super::{Flow, Md, Package, Para};

pub(super) fn convert(pkg: &mut Package, md: &mut Md) -> Result<String> {
    let styles = match pkg.part("word/styles.xml")? {
        Some(x) => heading_styles(&x)?,
        None => HashMap::new(),
    };
    let Some(doc) = pkg.part("word/document.xml")? else {
        bail!("not a Word document");
    };
    let mut flow = Flow::new(md);
    let mut text = String::new();
    let mut level: Option<usize> = None;
    let mut item = false;
    let mut in_p = false;
    let mut in_t = false;
    xml::walk(&doc, |ev| match ev {
        Ev::Open("p", _) => {
            text.clear();
            (level, item, in_p) = (None, false, true);
        }
        Ev::Open("pStyle", e) => {
            if let Some(id) = xml::attr(e, "val") {
                level = styles.get(&id).copied().or_else(|| level_of_name(&id));
            }
        }
        Ev::Open("outlineLvl", e) if level.is_none() => level = outline_level(e),
        Ev::Open("numPr", _) => item = true,
        Ev::Open("t", _) => in_t = true,
        Ev::Close("t") => in_t = false,
        Ev::Open("tab" | "br" | "cr", _) if in_p => text.push(' '),
        Ev::Text(t) if in_t => text.push_str(t),
        Ev::Close("p") => {
            in_p = false;
            let kind = match (level, item) {
                (Some(l), _) => Para::Heading(l),
                (None, true) => Para::Item,
                (None, false) => Para::Body,
            };
            flow.paragraph(&text, kind);
        }
        Ev::Open("tbl", _) => flow.table_open(),
        Ev::Close("tbl") => flow.table_close(),
        Ev::Close("tc") => flow.cell_close(),
        Ev::Close("tr") => flow.row_close(),
        _ => {}
    })?;
    Ok(flow.summary())
}

/// Nivel de título de cada estilo por id. El id cambia con el idioma de Word (`Heading1`,
/// `Ttulo1`), así que se lee el nombre interno (`heading 1`) o el nivel de esquema del estilo.
fn heading_styles(xml: &str) -> Result<HashMap<String, usize>> {
    let mut styles = HashMap::new();
    let mut id: Option<String> = None;
    let mut level: Option<usize> = None;
    xml::walk(xml, |ev| match ev {
        Ev::Open("style", e) => {
            id = xml::attr(e, "styleId");
            level = None;
        }
        Ev::Open("name", e) if id.is_some() => {
            level = level.or_else(|| xml::attr(e, "val").and_then(|n| level_of_name(&n)));
        }
        Ev::Open("outlineLvl", e) if id.is_some() => level = level.or_else(|| outline_level(e)),
        Ev::Close("style") => {
            if let (Some(i), Some(l)) = (id.take(), level) {
                styles.insert(i, l);
            }
        }
        _ => {}
    })?;
    Ok(styles)
}

/// `heading 2`, `Heading2` o `Title` como nivel de título.
fn level_of_name(name: &str) -> Option<usize> {
    let name = name.to_ascii_lowercase().replace(' ', "");
    if name == "title" {
        return Some(1);
    }
    name.strip_prefix("heading")?
        .parse()
        .ok()
        .filter(|l| *l >= 1)
}

/// `w:outlineLvl` va de 0 a 8; 9 es texto normal.
fn outline_level(e: &quick_xml::events::BytesStart) -> Option<usize> {
    let n: usize = xml::attr(e, "val")?.parse().ok()?;
    (n < 9).then_some(n + 1)
}
