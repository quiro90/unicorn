//! Correcciones de la persona desde el Manager: el título de un tema y el texto de las líneas
//! vigentes de una nota. Fechas, agente, sesión, tags y líneas reemplazadas no se tocan, y no se
//! suman líneas. Lo corregido vuelve a pasar por Blink, así `recall` lo busca por significado
//! igual que lo que escribió el modelo; no reemplaza otras líneas ni cambia fechas, porque no es
//! una conversación nueva.
use anyhow::{Result, bail, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;

use super::extract::Note;
use super::pipeline::{self, Embed};
use super::store::{tags_from, to_blob};
use super::topics::{self, MAX_LINE, MAX_TITLE};

/// El texto nuevo de una línea vigente; vacío la borra.
#[derive(Debug, Deserialize)]
pub struct LineEdit {
    pub id: i64,
    pub text: String,
}

/// Cambia el título de un tema. `false` si el tema no existe.
pub fn rename_topic(c: &Connection, topic: i64, title: &str) -> Result<bool> {
    let title = clean(title, MAX_TITLE);
    ensure!(!title.is_empty(), "the topic title cannot be empty");
    Ok(c.execute(
        "UPDATE topics SET title = ?2 WHERE id = ?1",
        params![topic, title],
    )? > 0)
}

/// Cambia o borra líneas vigentes de una nota y vuelve a calcular los vectores de sus líneas,
/// de la nota y del tema. `false` si la nota no existe. Falla sin cambiar nada si una línea no
/// es vigente de esta nota o si la nota quedaría sin líneas.
pub fn edit_note(c: &Connection, note: i64, edits: &[LineEdit], embed: Embed) -> Result<bool> {
    let Some(mut current) = Current::load(c, note)? else {
        return Ok(false);
    };
    let removed = current.apply(note, edits)?;
    for id in removed {
        c.execute("DELETE FROM lines WHERE id = ?1", [id])?;
    }
    let (_, whole, line_vectors) = pipeline::with_vectors(current.note(), embed);
    match whole {
        Some(whole) => {
            for ((id, text), vector) in current.lines.iter().zip(&line_vectors) {
                set_line(c, *id, text, vector.as_deref())?;
            }
            c.execute(
                "UPDATE notes SET vector = ?2 WHERE id = ?1",
                params![note, to_blob(Some(whole.as_slice()))],
            )?;
            topics::refresh_vector(c, current.topic)?;
        }
        // Sin Blink solo las líneas corregidas pierden su vector: corregir una palabra con el
        // motor caído no tiene que degradar la búsqueda por significado de toda la nota.
        None => {
            for (id, text) in current
                .lines
                .iter()
                .filter(|(id, _)| current.edited.contains(id))
            {
                set_line(c, *id, text, None)?;
            }
        }
    }
    Ok(true)
}

fn set_line(c: &Connection, id: i64, text: &str, vector: Option<&[f32]>) -> Result<()> {
    c.execute(
        "UPDATE lines SET text = ?2, vector = ?3 WHERE id = ?1",
        params![id, text, to_blob(vector)],
    )?;
    Ok(())
}

/// Lo vigente de una nota: lo que se edita y lo que hace falta para su vector.
struct Current {
    topic: i64,
    title: String,
    tags: Vec<String>,
    unverified: Vec<String>,
    /// Id y texto de cada línea vigente, en orden.
    lines: Vec<(i64, String)>,
    /// Ids de las líneas con texto corregido (no las borradas).
    edited: Vec<i64>,
}

impl Current {
    fn load(c: &Connection, note: i64) -> Result<Option<Current>> {
        let Some((topic, title, tags, unverified)) = c
            .query_row(
                "SELECT topic, title, tags, unverified FROM notes WHERE id = ?1",
                [note],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                    ))
                },
            )
            .optional()?
        else {
            return Ok(None);
        };
        let mut stmt = c.prepare(
            "SELECT id, text FROM lines WHERE note = ?1 AND replaced_by IS NULL ORDER BY id",
        )?;
        let lines = stmt
            .query_map([note], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Some(Current {
            topic,
            title,
            tags: tags_from(&tags),
            unverified: tags_from(&unverified),
            lines,
            edited: Vec::new(),
        }))
    }

    /// Aplica las correcciones en memoria y devuelve los ids de las líneas que se borran.
    fn apply(&mut self, note: i64, edits: &[LineEdit]) -> Result<Vec<i64>> {
        let mut removed = Vec::new();
        for edit in edits {
            let Some(i) = self.lines.iter().position(|(id, _)| *id == edit.id) else {
                bail!("line {} is not a current line of note {note}", edit.id);
            };
            let text = clean(&edit.text, MAX_LINE);
            if text.is_empty() {
                removed.push(self.lines.remove(i).0);
            } else {
                self.lines[i].1 = text;
                self.edited.push(edit.id);
            }
        }
        ensure!(
            !self.lines.is_empty(),
            "a note cannot be left without lines; delete it instead"
        );
        Ok(removed)
    }

    /// La nota como la ve Blink (`extract::render`), con las líneas ya corregidas.
    fn note(&self) -> Note {
        Note {
            title: self.title.clone(),
            lines: self.lines.iter().map(|(_, t)| t.clone()).collect(),
            tags: self.tags.clone(),
            unverified: self.unverified.clone(),
            ..Note::default()
        }
    }
}

/// Sin espacios en los bordes y dentro de los topes de lo que guarda la corrida (el recorte
/// puede caer justo después de un espacio).
fn clean(text: &str, max: usize) -> String {
    let mut text = text.trim().to_string();
    topics::cut(&mut text, max);
    text.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::super::store::Store;
    use super::super::topics::tests::{new, store, unit};
    use super::super::topics::{JOIN, save, view};
    use super::*;
    use crate::neural::Embedded;
    use crate::test_util::TempPath;

    /// Blink falso: el vector depende del largo del texto, así un cambio de texto se nota.
    fn fake(_: &str, texts: &[String]) -> Option<Embedded> {
        Some(Embedded {
            similarity: vec![None; texts.len()],
            vectors: texts
                .iter()
                .map(|t| unit([t.chars().count() as f32, 1.0]))
                .collect(),
        })
    }

    /// Una base con un tema de una nota con dos líneas.
    struct Fixture {
        _tmp: TempPath,
        s: Store,
        topic: i64,
        note: i64,
        lines: Vec<i64>,
    }

    fn base(name: &str) -> Fixture {
        let (tmp, mut s, p) = store(name);
        let note = new(
            "Interfaz",
            &["Se eligió `egui`.", "Tema oscuro pendiente."],
            &["ui"],
            Some([1.0, 0.0]),
            "s1",
        );
        let topic = s.write(|c| save(c, p, note, JOIN)).unwrap().topic;
        let v = view(s.conn(), topic, true).unwrap().unwrap();
        let lines = v.notes[0].lines.iter().map(|l| l.id).collect();
        Fixture {
            _tmp: tmp,
            s,
            topic,
            note: v.notes[0].id,
            lines,
        }
    }

    fn vector(c: &Connection, sql: &str, id: i64) -> Option<Vec<u8>> {
        c.query_row(sql, [id], |r| r.get(0)).unwrap()
    }

    #[test]
    fn renaming_trims_cuts_and_rejects_an_empty_title() {
        let Fixture { mut s, topic, .. } = base("sess-edit-rename");
        assert!(
            s.write(|c| rename_topic(c, topic, "  Interfaz gráfica "))
                .unwrap()
        );
        assert_eq!(
            view(s.conn(), topic, true).unwrap().unwrap().title,
            "Interfaz gráfica"
        );
        let long = "á".repeat(MAX_TITLE + 10);
        s.write(|c| rename_topic(c, topic, &long)).unwrap();
        let title = view(s.conn(), topic, true).unwrap().unwrap().title;
        assert_eq!(title.chars().count(), MAX_TITLE);
        assert!(s.write(|c| rename_topic(c, topic, "   ")).is_err());
        assert!(!s.write(|c| rename_topic(c, topic + 99, "Otro")).unwrap());
    }

    #[test]
    fn editing_a_line_changes_its_text_and_every_vector_but_no_date() {
        let Fixture {
            mut s,
            topic,
            note,
            lines: ids,
            ..
        } = base("sess-edit-line");
        let before = |c: &Connection| {
            (
                vector(c, "SELECT vector FROM lines WHERE id = ?1", ids[0]),
                vector(c, "SELECT vector FROM notes WHERE id = ?1", note),
                vector(c, "SELECT vector FROM topics WHERE id = ?1", topic),
                c.query_row("SELECT updated FROM topics WHERE id = ?1", [topic], |r| {
                    r.get::<_, String>(0)
                })
                .unwrap(),
                c.query_row("SELECT at FROM notes WHERE id = ?1", [note], |r| {
                    r.get::<_, String>(0)
                })
                .unwrap(),
            )
        };
        let old = before(s.conn());
        let edits = [LineEdit {
            id: ids[0],
            text: " Se eligió `iced` por su licencia. ".into(),
        }];
        assert!(s.write(|c| edit_note(c, note, &edits, &fake)).unwrap());
        let new = before(s.conn());
        let lines = &view(s.conn(), topic, true).unwrap().unwrap().notes[0].lines;
        assert_eq!(lines[0].text, "Se eligió `iced` por su licencia.");
        assert_eq!(lines[1].text, "Tema oscuro pendiente.");
        assert_ne!(old.0, new.0);
        assert_ne!(old.1, new.1);
        assert_ne!(old.2, new.2);
        assert_eq!((old.3, old.4), (new.3, new.4));
    }

    #[test]
    fn an_empty_line_is_removed_but_a_note_cannot_be_left_empty() {
        let Fixture {
            mut s,
            topic,
            note,
            lines: ids,
            ..
        } = base("sess-edit-empty");
        let one = [LineEdit {
            id: ids[1],
            text: "  ".into(),
        }];
        assert!(s.write(|c| edit_note(c, note, &one, &fake)).unwrap());
        assert_eq!(
            view(s.conn(), topic, true).unwrap().unwrap().notes[0]
                .lines
                .len(),
            1
        );
        let last = [LineEdit {
            id: ids[0],
            text: String::new(),
        }];
        assert!(s.write(|c| edit_note(c, note, &last, &fake)).is_err());
        assert_eq!(
            view(s.conn(), topic, true).unwrap().unwrap().notes[0]
                .lines
                .len(),
            1
        );
    }

    #[test]
    fn a_line_that_is_not_current_in_the_note_fails_and_changes_nothing() {
        let Fixture {
            mut s,
            topic,
            note,
            lines: ids,
            ..
        } = base("sess-edit-foreign");
        s.write(|c| {
            c.execute(
                "UPDATE lines SET replaced_by = ?2 WHERE id = ?1",
                params![ids[1], ids[0]],
            )?;
            Ok(())
        })
        .unwrap();
        let edits = [
            LineEdit {
                id: ids[0],
                text: "Cambio".into(),
            },
            LineEdit {
                id: ids[1],
                text: "Reemplazada".into(),
            },
        ];
        assert!(s.write(|c| edit_note(c, note, &edits, &fake)).is_err());
        let foreign = [LineEdit {
            id: ids[0] + 99,
            text: "Otra".into(),
        }];
        assert!(s.write(|c| edit_note(c, note, &foreign, &fake)).is_err());
        let lines = &view(s.conn(), topic, true).unwrap().unwrap().notes[0].lines;
        assert_eq!(lines[0].text, "Se eligió `egui`.");
        assert!(lines[1].replaced);
        assert!(!s.write(|c| edit_note(c, note + 99, &[], &fake)).unwrap());
    }

    #[test]
    fn without_blink_only_the_edited_line_loses_its_vector() {
        let Fixture {
            mut s,
            topic,
            note,
            lines: ids,
            ..
        } = base("sess-edit-noblink");
        let line = "SELECT vector FROM lines WHERE id = ?1";
        let (other, whole, average) = (
            vector(s.conn(), line, ids[1]),
            vector(s.conn(), "SELECT vector FROM notes WHERE id = ?1", note),
            vector(s.conn(), "SELECT vector FROM topics WHERE id = ?1", topic),
        );
        let edits = [LineEdit {
            id: ids[0],
            text: "Se eligió `iced`.".into(),
        }];
        assert!(
            s.write(|c| edit_note(c, note, &edits, &|_, _| None))
                .unwrap()
        );
        assert_eq!(
            view(s.conn(), topic, true).unwrap().unwrap().notes[0].lines[0].text,
            "Se eligió `iced`."
        );
        assert!(vector(s.conn(), line, ids[0]).is_none());
        assert!(other.is_some());
        assert_eq!(vector(s.conn(), line, ids[1]), other);
        assert_eq!(
            vector(s.conn(), "SELECT vector FROM notes WHERE id = ?1", note),
            whole
        );
        assert_eq!(
            vector(s.conn(), "SELECT vector FROM topics WHERE id = ?1", topic),
            average
        );
    }

    #[test]
    fn a_successful_edit_leaves_replacements_as_they_were() {
        let Fixture {
            mut s,
            note,
            lines: ids,
            ..
        } = base("sess-edit-replaced");
        // la primera línea ya fue reemplazada por la segunda; se corrige la segunda
        s.write(|c| {
            c.execute(
                "UPDATE lines SET replaced_by = ?2 WHERE id = ?1",
                params![ids[0], ids[1]],
            )?;
            Ok(())
        })
        .unwrap();
        let edits = [LineEdit {
            id: ids[1],
            text: "Tema oscuro listo.".into(),
        }];
        assert!(s.write(|c| edit_note(c, note, &edits, &fake)).unwrap());
        let replaced_by = |id: i64| {
            s.conn()
                .query_row("SELECT replaced_by FROM lines WHERE id = ?1", [id], |r| {
                    r.get::<_, Option<i64>>(0)
                })
                .unwrap()
        };
        assert_eq!(replaced_by(ids[0]), Some(ids[1]));
        assert_eq!(replaced_by(ids[1]), None);
    }
}
