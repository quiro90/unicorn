//! OpenDocument (LibreOffice): texto, planilla y presentación comparten `content.xml` y los
//! mismos elementos de párrafo (`text:p`, `text:h`).
use anyhow::{Result, bail};

use super::xml::{self, Ev};
use super::{Flow, Kind, MAX_COLS, Md, Package, Para, Sheets, Slide, Slides, clean};

/// Repeticiones de una fila con datos que se escriben: una fila repetida miles de veces es
/// formato, no datos.
const MAX_ROW_REPEAT: usize = 100;

pub(super) fn convert(kind: Kind, pkg: &mut Package, md: &mut Md) -> Result<String> {
    let Some(content) = pkg.part("content.xml")? else {
        bail!("not an OpenDocument file");
    };
    match kind {
        Kind::Ods => spreadsheet(&content, md),
        Kind::Odp => presentation(&content, md),
        _ => text(&content, md),
    }
}

/// Párrafo en armado: los `text:p` anidados (notas al pie dentro de un párrafo) se suman al de
/// afuera, y los comentarios (`office:annotation`) no son texto del documento.
#[derive(Default)]
struct Paragraph {
    depth: usize,
    skip: usize,
    text: String,
}

impl Paragraph {
    /// Trata los eventos de párrafo. Devuelve el texto cuando se cierra el de más afuera.
    fn feed(&mut self, ev: &Ev) -> Option<String> {
        match ev {
            Ev::Open("p" | "h", _) => {
                if self.depth == 0 {
                    self.text.clear();
                }
                self.depth += 1;
            }
            Ev::Close("p" | "h") if self.depth > 0 => {
                self.depth -= 1;
                if self.depth == 0 {
                    return Some(clean(&self.text));
                }
            }
            Ev::Open("annotation", _) => self.skip += 1,
            Ev::Close("annotation") => self.skip = self.skip.saturating_sub(1),
            Ev::Open("s" | "tab" | "line-break", _) if self.depth > 0 => self.text.push(' '),
            Ev::Text(t) if self.depth > 0 && self.skip == 0 => self.text.push_str(t),
            _ => {}
        }
        None
    }
}

fn text(xml: &str, md: &mut Md) -> Result<String> {
    let mut flow = Flow::new(md);
    let mut paragraph = Paragraph::default();
    let mut heading: Option<usize> = None;
    let mut lists = 0usize;
    xml::walk(xml, |ev| {
        match &ev {
            Ev::Open("h", e) if paragraph.depth == 0 => {
                heading = Some(
                    xml::attr(e, "outline-level")
                        .and_then(|l| l.parse().ok())
                        .unwrap_or(1),
                );
            }
            Ev::Open("list", _) => lists += 1,
            Ev::Close("list") => lists = lists.saturating_sub(1),
            Ev::Open("table", _) => flow.table_open(),
            Ev::Close("table") => flow.table_close(),
            Ev::Close("table-cell" | "covered-table-cell") => flow.cell_close(),
            Ev::Close("table-row") => flow.row_close(),
            _ => {}
        }
        if let Some(text) = paragraph.feed(&ev) {
            let kind = match (heading.take(), lists) {
                (Some(l), _) => Para::Heading(l),
                (None, 0) => Para::Body,
                (None, _) => Para::Item,
            };
            flow.paragraph(&text, kind);
        }
    })?;
    Ok(flow.summary())
}

/// Hojas de `table:table`. Las celdas y filas repetidas (`number-*-repeated`) se expanden con
/// tope; se muestra el texto con formato de la celda (lo que ve la persona) o, si no hay, su
/// valor.
fn spreadsheet(xml: &str, md: &mut Md) -> Result<String> {
    let mut out = Sheets::new(md);
    let mut name = String::new();
    let mut rows: Vec<(u32, Vec<String>)> = vec![];
    let mut cells: Vec<String> = vec![];
    let mut row = 0u32;
    let (mut row_repeat, mut cell_repeat) = (1usize, 1usize);
    let mut value: Option<String> = None;
    let mut cell_text = String::new();
    let mut paragraph = Paragraph::default();
    xml::walk(xml, |ev| {
        match &ev {
            Ev::Open("table", e) => {
                name = xml::attr(e, "name").unwrap_or_default();
                row = 0;
            }
            Ev::Close("table") => out.sheet(&name, std::mem::take(&mut rows)),
            Ev::Open("table-row", e) => {
                row_repeat = repeat(e, "number-rows-repeated");
                cells.clear();
            }
            Ev::Open("table-cell" | "covered-table-cell", e) => {
                cell_repeat = repeat(e, "number-columns-repeated");
                value = cell_value(e);
                cell_text.clear();
            }
            Ev::Close("table-cell" | "covered-table-cell") => {
                let text = clean(&cell_text);
                let v = if text.is_empty() {
                    value.take().unwrap_or_default()
                } else {
                    text
                };
                let room = MAX_COLS.saturating_sub(cells.len());
                cells.extend(std::iter::repeat_n(v, cell_repeat.min(room)));
            }
            Ev::Close("table-row") => {
                if cells.iter().any(|c| !c.is_empty()) {
                    for _ in 0..row_repeat.min(MAX_ROW_REPEAT) {
                        row += 1;
                        rows.push((row, cells.clone()));
                    }
                } else {
                    row += u32::try_from(row_repeat).unwrap_or(u32::MAX);
                }
            }
            _ => {}
        }
        if let Some(text) = paragraph.feed(&ev) {
            if !cell_text.is_empty() {
                cell_text.push(' ');
            }
            cell_text.push_str(&text);
        }
    })?;
    Ok(out.summary())
}

fn repeat(e: &quick_xml::events::BytesStart, name: &str) -> usize {
    xml::attr(e, name)
        .and_then(|n| n.parse().ok())
        .unwrap_or(1)
        .max(1)
}

/// Valor guardado de una celda según su tipo (`office:value-type`).
fn cell_value(e: &quick_xml::events::BytesStart) -> Option<String> {
    let attr = match xml::attr(e, "value-type")?.as_str() {
        "float" | "percentage" | "currency" => "value",
        "date" => "date-value",
        "time" => "time-value",
        "boolean" => "boolean-value",
        _ => return None,
    };
    xml::attr(e, attr)
}

/// Páginas de `draw:page`: el marco de clase `title` es el título y lo de `presentation:notes`,
/// las notas.
fn presentation(xml: &str, md: &mut Md) -> Result<String> {
    let mut out = Slides::new(md);
    let mut slide = Slide::default();
    let mut class = String::new();
    let mut in_notes = false;
    let mut paragraph = Paragraph::default();
    xml::walk(xml, |ev| {
        match &ev {
            Ev::Open("page", _) => slide = Slide::default(),
            Ev::Close("page") => out.slide(&slide),
            Ev::Open("notes", _) => in_notes = true,
            Ev::Close("notes") => in_notes = false,
            Ev::Open("frame", e) => class = xml::attr(e, "class").unwrap_or_default(),
            _ => {}
        }
        if let Some(text) = paragraph.feed(&ev)
            && !text.is_empty()
        {
            if in_notes {
                slide.notes.push(text);
            } else if class == "title" {
                slide.title.push(text);
            } else {
                slide.body.push(text);
            }
        }
    })?;
    Ok(out.summary())
}
