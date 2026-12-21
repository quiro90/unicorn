//! PowerPoint: diapositivas en el orden de la presentación, con título, texto y notas.
use anyhow::{Result, bail};

use super::xml::{self, Ev};
use super::{Md, Package, Slide, Slides, clean, relationships, resolve, targets};

/// Marcadores de posición que no son contenido (número, fecha, pie).
const CHROME: &[&str] = &["sldNum", "dt", "ftr", "hdr", "sldImg"];

pub(super) fn convert(pkg: &mut Package, md: &mut Md) -> Result<String> {
    let Some(presentation) = pkg.part("ppt/presentation.xml")? else {
        bail!("not a PowerPoint presentation");
    };
    let mut ids = vec![];
    xml::walk(&presentation, |ev| {
        if let Ev::Open("sldId", e) = ev {
            ids.extend(xml::attr(e, "r:id"));
        }
    })?;
    let rels = targets(pkg, "ppt/_rels/presentation.xml.rels")?;
    let mut out = Slides::new(md);
    for id in ids {
        let Some(target) = rels.get(&id) else {
            continue;
        };
        let path = resolve("ppt", target);
        let Some(xml) = pkg.part(&path)? else {
            continue;
        };
        let mut slide = Slide::default();
        for (placeholder, paragraphs) in shapes(&xml)? {
            match placeholder.as_deref() {
                Some("title" | "ctrTitle") => slide.title.extend(paragraphs),
                Some(p) if CHROME.contains(&p) => {}
                _ => slide.body.extend(paragraphs),
            }
        }
        slide.notes = notes(pkg, &path)?;
        out.slide(&slide);
    }
    Ok(out.summary())
}

/// Notas del orador de la diapositiva `path`: el cuadro de texto del cuerpo de su `notesSlide`.
fn notes(pkg: &mut Package, slide: &str) -> Result<Vec<String>> {
    let (dir, file) = slide.rsplit_once('/').unwrap_or(("", slide));
    let rels = relationships(pkg, &format!("{dir}/_rels/{file}.rels"))?;
    let Some(rel) = rels.iter().find(|r| r.kind.ends_with("/notesSlide")) else {
        return Ok(vec![]);
    };
    let Some(xml) = pkg.part(&resolve(dir, &rel.target))? else {
        return Ok(vec![]);
    };
    Ok(shapes(&xml)?
        .into_iter()
        .filter(|(p, _)| p.as_deref() == Some("body"))
        .flat_map(|(_, paragraphs)| paragraphs)
        .collect())
}

/// Párrafos de cada forma con su tipo de marcador (`title`, `body`…; `obj` si no lo dice). El
/// texto fuera de una forma (tablas) va como cuerpo.
fn shapes(xml: &str) -> Result<Vec<(Option<String>, Vec<String>)>> {
    type Shape = (Option<String>, Vec<String>);
    let mut done: Vec<Shape> = vec![];
    let mut current: Option<Shape> = None;
    let mut loose: Vec<String> = vec![];
    let mut text = String::new();
    let mut in_t = false;
    xml::walk(xml, |ev| match ev {
        Ev::Open("sp", _) => current = Some((None, vec![])),
        Ev::Close("sp") => done.extend(current.take()),
        Ev::Open("ph", e) => {
            if let Some(shape) = current.as_mut() {
                shape.0 = Some(xml::attr(e, "type").unwrap_or_else(|| "obj".into()));
            }
        }
        Ev::Open("p", _) => text.clear(),
        Ev::Open("t", _) => in_t = true,
        Ev::Close("t") => in_t = false,
        Ev::Open("br", _) => text.push(' '),
        Ev::Text(t) if in_t => text.push_str(t),
        Ev::Close("p") => {
            let line = clean(&text);
            if line.is_empty() {
                return;
            }
            match current.as_mut() {
                Some(shape) => shape.1.push(line),
                None => loose.push(line),
            }
        }
        _ => {}
    })?;
    done.push((None, loose));
    Ok(done)
}
