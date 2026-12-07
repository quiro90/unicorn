//! Documentos de Office (OOXML) y ODF a Markdown. Recibe bytes y no conoce rutas ni red: sirve
//! igual para un archivo del proyecto, una entrada de un comprimido o una respuesta web. El
//! Markdown conserva títulos, listas y tablas, que es lo que usan el fragmentador local y
//! `distill`. Cada formato traduce su XML a los mismos tres armados: texto con títulos y tablas
//! (`Flow`), hojas (`Sheets`) y diapositivas (`Slides`).
use std::collections::HashMap;
use std::io::Cursor;

use anyhow::{Result, anyhow};
use zip::ZipArchive;

use super::archive;

mod docx;
mod odf;
mod pptx;
pub(crate) mod xlsx;
mod xml;

/// Tope de una parte descomprimida (un `document.xml`, una hoja): corta un zip bomb sin limitar
/// documentos reales, que rara vez pasan de unos pocos MB de XML.
const PART_CAP: u64 = 64 * 1024 * 1024;

/// Columnas por fila: más allá suele haber celdas con formato y sin datos.
const MAX_COLS: usize = 64;

/// Filas de datos por bloque de una hoja. Cada bloque repite el encabezado para que un fragmento
/// se entienda solo.
const ROWS_PER_BLOCK: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Docx,
    Xlsx,
    Pptx,
    Odt,
    Ods,
    Odp,
}

impl Kind {
    /// El formato por la extensión de `path`.
    pub fn of(path: &str) -> Option<Kind> {
        let ext = path.rsplit_once('.')?.1.to_ascii_lowercase();
        Some(match ext.as_str() {
            "docx" => Kind::Docx,
            "xlsx" => Kind::Xlsx,
            "pptx" => Kind::Pptx,
            "odt" => Kind::Odt,
            "ods" => Kind::Ods,
            "odp" => Kind::Odp,
            _ => return None,
        })
    }

    /// El formato por el tipo MIME de una respuesta web.
    pub fn from_mime(mime: &str) -> Option<Kind> {
        Some(match mime {
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document" => Kind::Docx,
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" => Kind::Xlsx,
            "application/vnd.openxmlformats-officedocument.presentationml.presentation" => {
                Kind::Pptx
            }
            "application/vnd.oasis.opendocument.text" => Kind::Odt,
            "application/vnd.oasis.opendocument.spreadsheet" => Kind::Ods,
            "application/vnd.oasis.opendocument.presentation" => Kind::Odp,
            _ => return None,
        })
    }

    /// El documento de una respuesta web: por su tipo MIME o, si el servidor no lo dice bien
    /// (falta o es `application/octet-stream`), por la extensión de la URL.
    pub fn of_response(mime: Option<&str>, url: &str) -> Option<Kind> {
        match mime {
            Some(m) if m != "application/octet-stream" => Kind::from_mime(m),
            _ => {
                let path = url.split(['?', '#']).next().unwrap_or(url);
                Kind::of(path)
            }
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Docx => "docx",
            Kind::Xlsx => "xlsx",
            Kind::Pptx => "pptx",
            Kind::Odt => "odt",
            Kind::Ods => "ods",
            Kind::Odp => "odp",
        }
    }
}

/// Un documento convertido: el Markdown y un resumen para la nota de salida
/// (`xlsx, 3 sheets, 1200 rows`).
pub struct Converted {
    pub markdown: String,
    pub summary: String,
}

/// Convierte un documento de tipo `kind` a Markdown de hasta `max_out` bytes. Lo que no entra se
/// corta y el resumen lo dice.
pub fn to_markdown(kind: Kind, bytes: &[u8], max_out: usize) -> Result<Converted> {
    let mut pkg = Package::open(bytes)?;
    let mut md = Md::new(max_out);
    let counts = match kind {
        Kind::Docx => docx::convert(&mut pkg, &mut md)?,
        Kind::Xlsx => xlsx::convert(&mut pkg, &mut md)?,
        Kind::Pptx => pptx::convert(&mut pkg, &mut md)?,
        Kind::Odt | Kind::Ods | Kind::Odp => odf::convert(kind, &mut pkg, &mut md)?,
    };
    let cut = if md.cut { ", truncated" } else { "" };
    Ok(Converted {
        summary: format!("{}, {counts}{cut}", kind.name()),
        markdown: md.out,
    })
}

/// El zip del documento y sus partes XML.
struct Package<'a> {
    zip: ZipArchive<Cursor<&'a [u8]>>,
}

impl<'a> Package<'a> {
    fn open(bytes: &'a [u8]) -> Result<Self> {
        Ok(Package {
            zip: ZipArchive::new(Cursor::new(bytes))?,
        })
    }

    /// Texto de la parte `name`; `None` si el paquete no la tiene.
    fn part(&mut self, name: &str) -> Result<Option<String>> {
        let bytes = archive::zip_entry(&mut self.zip, name, PART_CAP)
            .map_err(|e| anyhow!("{name}: {e}"))?;
        Ok(bytes.map(|b| String::from_utf8_lossy(&b).into_owned()))
    }
}

/// Una relación de un `.rels` (OOXML): de un id a otra parte.
struct Rel {
    id: String,
    kind: String,
    target: String,
}

fn relationships(pkg: &mut Package, path: &str) -> Result<Vec<Rel>> {
    let Some(xml) = pkg.part(path)? else {
        return Ok(vec![]);
    };
    let mut rels = vec![];
    xml::walk(&xml, |ev| {
        if let xml::Ev::Open("Relationship", e) = ev {
            rels.push(Rel {
                id: xml::attr(e, "Id").unwrap_or_default(),
                kind: xml::attr(e, "Type").unwrap_or_default(),
                target: xml::attr(e, "Target").unwrap_or_default(),
            });
        }
    })?;
    Ok(rels)
}

/// Destinos por id de las relaciones de `path`.
fn targets(pkg: &mut Package, path: &str) -> Result<HashMap<String, String>> {
    Ok(relationships(pkg, path)?
        .into_iter()
        .map(|r| (r.id, r.target))
        .collect())
}

/// Ruta dentro del paquete de `target`, relativo a la carpeta `dir` (`../` incluido) o absoluto.
fn resolve(dir: &str, target: &str) -> String {
    if let Some(abs) = target.strip_prefix('/') {
        return abs.to_owned();
    }
    let mut parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
    for p in target.split('/') {
        match p {
            ".." => {
                parts.pop();
            }
            "." | "" => {}
            p => parts.push(p),
        }
    }
    parts.join("/")
}

/// Espacios colapsados: el XML trae saltos y tabulaciones de formato, no de contenido.
fn clean(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Markdown en armado, con tope de bytes.
struct Md {
    out: String,
    cap: usize,
    cut: bool,
    last: Last,
}

#[derive(PartialEq)]
enum Last {
    Nothing,
    Block,
    Item,
}

impl Md {
    fn new(cap: usize) -> Self {
        Md {
            out: String::new(),
            cap,
            cut: false,
            last: Last::Nothing,
        }
    }

    fn heading(&mut self, level: usize, text: &str) {
        self.block(&format!("{} {text}", "#".repeat(level.clamp(1, 6))));
    }

    /// Párrafo, tabla o cita: separado por una línea en blanco.
    fn block(&mut self, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        let gap = if self.last == Last::Nothing { "" } else { "\n" };
        if self.push(&format!("{gap}{text}\n")) {
            self.last = Last::Block;
        }
    }

    /// Ítem de lista: pegado al anterior, separado de un párrafo.
    fn item(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        let gap = if self.last == Last::Block { "\n" } else { "" };
        if self.push(&format!("{gap}- {text}\n")) {
            self.last = Last::Item;
        }
    }

    fn table(&mut self, rows: &[Vec<String>]) {
        let width = rows.iter().map(Vec::len).max().unwrap_or(0).min(MAX_COLS);
        if width == 0 {
            return;
        }
        let line = |row: &[String]| {
            let cells: Vec<String> = (0..width)
                .map(|i| row.get(i).map_or(String::new(), |c| c.replace('|', "\\|")))
                .collect();
            format!("| {} |", cells.join(" | "))
        };
        let mut lines = vec![line(&rows[0]), format!("|{}", "---|".repeat(width))];
        lines.extend(rows[1..].iter().map(|r| line(r)));
        self.block(&lines.join("\n"));
    }

    /// Agrega `text` si entra en el tope; si no, marca el corte y no agrega nada más.
    fn push(&mut self, text: &str) -> bool {
        if self.cut || self.out.len() + text.len() > self.cap {
            self.cut = true;
            return false;
        }
        self.out.push_str(text);
        true
    }
}

/// Qué es un párrafo de un documento de texto.
enum Para {
    Heading(usize),
    Item,
    Body,
}

/// Documento de texto (docx, odt): párrafos, títulos, listas y tablas, con tablas anidadas
/// aplanadas en la celda que las contiene.
struct Flow<'m> {
    md: &'m mut Md,
    tables: Vec<Table>,
    headings: usize,
    done_tables: usize,
}

#[derive(Default)]
struct Table {
    rows: Vec<Vec<String>>,
    row: Vec<String>,
    cell: String,
}

impl<'m> Flow<'m> {
    fn new(md: &'m mut Md) -> Self {
        Flow {
            md,
            tables: vec![],
            headings: 0,
            done_tables: 0,
        }
    }

    fn paragraph(&mut self, text: &str, kind: Para) {
        let text = clean(text);
        if text.is_empty() {
            return;
        }
        if let Some(t) = self.tables.last_mut() {
            if !t.cell.is_empty() {
                t.cell.push(' ');
            }
            t.cell.push_str(&text);
            return;
        }
        match kind {
            Para::Heading(level) => {
                self.headings += 1;
                self.md.heading(level, &text);
            }
            Para::Item => self.md.item(&text),
            Para::Body => self.md.block(&text),
        }
    }

    fn table_open(&mut self) {
        self.tables.push(Table::default());
    }

    fn cell_close(&mut self) {
        if let Some(t) = self.tables.last_mut() {
            let cell = std::mem::take(&mut t.cell);
            t.row.push(cell);
        }
    }

    fn row_close(&mut self) {
        if let Some(t) = self.tables.last_mut() {
            let row = std::mem::take(&mut t.row);
            if row.iter().any(|c| !c.is_empty()) {
                t.rows.push(row);
            }
        }
    }

    fn table_close(&mut self) {
        let Some(t) = self.tables.pop() else {
            return;
        };
        if self.tables.is_empty() {
            self.md.table(&t.rows);
            self.done_tables += 1;
        } else {
            let text: Vec<String> = t.rows.iter().map(|r| r.join(" ")).collect();
            self.paragraph(&text.join(" "), Para::Body);
        }
    }

    fn summary(&self) -> String {
        format!("{} headings, {} tables", self.headings, self.done_tables)
    }
}

/// Planilla (xlsx, ods): una sección por hoja y bloques de filas con el encabezado repetido.
struct Sheets<'m> {
    md: &'m mut Md,
    sheets: usize,
    rows: usize,
}

impl<'m> Sheets<'m> {
    fn new(md: &'m mut Md) -> Self {
        Sheets {
            md,
            sheets: 0,
            rows: 0,
        }
    }

    /// Una hoja: filas con su número real; la primera es el encabezado.
    fn sheet(&mut self, name: &str, mut rows: Vec<(u32, Vec<String>)>) {
        for (_, cells) in &mut rows {
            cells.truncate(MAX_COLS);
            while cells.last().is_some_and(String::is_empty) {
                cells.pop();
            }
        }
        rows.retain(|(_, cells)| !cells.is_empty());
        let Some(((_, header), data)) = rows.split_first() else {
            return;
        };
        self.sheets += 1;
        self.rows += rows.len();
        self.md.heading(2, name);
        if data.is_empty() {
            self.md.table(std::slice::from_ref(header));
        }
        for (i, block) in data.chunks(ROWS_PER_BLOCK).enumerate() {
            if i > 0 {
                let (first, last) = (block[0].0, block[block.len() - 1].0);
                self.md.heading(3, &format!("{name} · rows {first}-{last}"));
            }
            let mut table = vec![header.clone()];
            table.extend(block.iter().map(|(_, cells)| cells.clone()));
            self.md.table(&table);
        }
    }

    fn summary(&self) -> String {
        format!("{} sheets, {} rows", self.sheets, self.rows)
    }
}

/// Una diapositiva: título, texto y notas del orador.
#[derive(Default)]
struct Slide {
    title: Vec<String>,
    body: Vec<String>,
    notes: Vec<String>,
}

/// Presentación (pptx, odp): una sección por diapositiva.
struct Slides<'m> {
    md: &'m mut Md,
    count: usize,
}

impl<'m> Slides<'m> {
    fn new(md: &'m mut Md) -> Self {
        Slides { md, count: 0 }
    }

    fn slide(&mut self, s: &Slide) {
        self.count += 1;
        let title = s.title.join(" ");
        if title.is_empty() {
            self.md.heading(2, &format!("Slide {}", self.count));
        } else {
            self.md
                .heading(2, &format!("Slide {}: {title}", self.count));
        }
        for line in &s.body {
            self.md.item(line);
        }
        if !s.notes.is_empty() {
            self.md.block(&format!("> notes: {}", s.notes.join(" ")));
        }
    }

    fn summary(&self) -> String {
        format!("{} slides", self.count)
    }
}

#[cfg(test)]
pub(crate) mod tests;
