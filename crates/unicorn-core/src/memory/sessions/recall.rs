//! La parte en caliente de la memoria de sesiones, sin LLM: `unicorn recall "tema"` busca en
//! los temas guardados con Blink y léxico, y la guía de inicio puede sumar una línea con los
//! temas que tienen algo pendiente. Solo leen `sessions.db`, con una espera corta: si la base
//! falta o está ocupada, no hay salida de memoria. Lo que se muestra es una pista, no una
//! verdad: la etiqueta lo dice.
use std::io::Write;
use std::path::Path;
use std::time::Duration;

use rusqlite::Connection;

use super::run::{DB, EVENTS, Shown};
use super::store::{Store, from_blob, tags_from};
use super::topics::{self, OPEN_MARKERS, TopicView};
use crate::semantic::dot;
use crate::tokenize::{fold, is_stopword, tokenize};
use crate::tokens::estimate_tokens;

/// Espera máxima por la base en caliente.
const BUSY: Duration = Duration::from_millis(20);
/// Temas que muestra `recall` como mucho.
const TOP: usize = 3;
/// Tope de la salida.
const MAX_TOKENS: usize = 600;
/// Puntaje mínimo de un tema (con Blink: 0,7 × similitud + 0,3 × palabras; sin Blink: palabras).
const MIN_SCORE: f32 = 0.35;
const MIN_LEXICAL: f32 = 0.5;
/// Peso de la similitud frente a las palabras de la consulta presentes en el tema.
const SEMANTIC_WEIGHT: f32 = 0.7;
/// Temas que nombra la línea de inicio como mucho.
const START_TOPICS: usize = 3;

/// Qué buscar.
pub struct Query<'a> {
    pub text: &'a str,
    /// Raíz del proyecto; `None` = todos.
    pub project: Option<&'a str>,
    /// Con las líneas reemplazadas.
    pub history: bool,
    /// Sesión del agente que pregunta, si se sabe (para no contar dos veces).
    pub session: &'a str,
}

/// Vector Blink de la consulta (multilingüe); `None` sin motor.
pub type QueryVector<'a> = &'a dyn Fn(&str) -> Option<Vec<f32>>;

/// La respuesta de `recall` en texto (etiquetas en inglés, notas en su idioma).
pub fn recall(dir: &Path, query: &Query, vector: QueryVector, now: u64) -> String {
    let Some(store) = Store::open_existing(&dir.join(DB), BUSY) else {
        return "no session memory yet\n".into();
    };
    let found = search(store.conn(), query, vector).unwrap_or_default();
    if found.is_empty() {
        return "no session memory for this\n".into();
    }
    let mut out = String::new();
    let mut shown = Vec::new();
    for id in found {
        let Ok(Some(view)) = topics::view(store.conn(), id, query.history) else {
            continue;
        };
        let text = render(&view);
        if !out.is_empty() && estimate_tokens(&out) + estimate_tokens(&text) > MAX_TOKENS {
            break;
        }
        out.push_str(&clip(&text, MAX_TOKENS));
        shown.push(id);
    }
    log_shown(dir, &shown, query.session, now);
    out
}

/// Una línea para la guía de inicio con los temas del proyecto que tienen algo pendiente;
/// `None` si no hay (o la base falta o está ocupada).
pub fn start_line(dir: &Path, project: &str) -> Option<String> {
    let store = Store::open_existing(&dir.join(DB), BUSY)?;
    let c = store.conn();
    let mut stmt = c
        .prepare(
            "SELECT t.id, t.title FROM topics t JOIN projects p ON t.project = p.id
             WHERE p.root = ?1 ORDER BY t.updated DESC LIMIT 50",
        )
        .ok()?;
    let rows: Vec<(i64, String)> = stmt
        .query_map([project], |r| Ok((r.get(0)?, r.get(1)?)))
        .ok()?
        .filter_map(Result::ok)
        .collect();
    let open: Vec<String> = rows
        .into_iter()
        .filter(|(id, _)| {
            topics::current_lines(c, *id)
                .is_ok_and(|lines| lines.iter().any(|l| topics::mentions(l, &OPEN_MARKERS)))
        })
        .take(START_TOPICS)
        .map(|(_, title)| format!("\"{title}\""))
        .collect();
    (!open.is_empty()).then(|| {
        format!(
            "-- session memory: open items in {}; run unicorn recall \"<topic>\"",
            open.join(", ")
        )
    })
}

/// Ids de los mejores temas que pasan el umbral.
fn search(c: &Connection, query: &Query, vector: QueryVector) -> rusqlite::Result<Vec<i64>> {
    let words: Vec<String> = tokenize(query.text)
        .into_iter()
        .map(|t| fold(&t))
        .filter(|t| !is_stopword(t))
        .collect();
    let qv = vector(query.text);
    let (sql, filter) = match query.project {
        Some(root) => (
            "SELECT t.id, t.title, t.tags, t.vector FROM topics t JOIN projects p ON t.project = p.id
             WHERE p.root = ?1",
            root,
        ),
        None => (
            "SELECT t.id, t.title, t.tags, t.vector FROM topics t WHERE ?1 = ?1",
            "",
        ),
    };
    let mut stmt = c.prepare(sql)?;
    let rows = stmt.query_map([filter], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            tags_from(&r.get::<_, String>(2)?),
            from_blob(r.get(3)?),
        ))
    })?;
    let mut scored = Vec::new();
    for row in rows {
        let (id, title, tags, tv) = row?;
        let lines = topics::current_lines(c, id).unwrap_or_default();
        let text = fold(&format!("{title} {} {}", tags.join(" "), lines.join(" ")));
        let lexical = if words.is_empty() {
            0.0
        } else {
            words.iter().filter(|w| text.contains(w.as_str())).count() as f32 / words.len() as f32
        };
        let score = match (qv.as_deref(), tv.as_deref()) {
            (Some(a), Some(b)) => SEMANTIC_WEIGHT * dot(a, b) + (1.0 - SEMANTIC_WEIGHT) * lexical,
            _ => lexical,
        };
        let min = if qv.is_some() && tv.is_some() {
            MIN_SCORE
        } else {
            MIN_LEXICAL
        };
        if score >= min {
            scored.push((score, id));
        }
    }
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    Ok(scored.into_iter().take(TOP).map(|(_, id)| id).collect())
}

/// Un tema: título, fecha de la nota más nueva y sus líneas con la fecha de cada nota.
fn render(view: &TopicView) -> String {
    let last = view
        .notes
        .first()
        .map_or("", |n| n.at.get(..10).unwrap_or(&n.at));
    let notes = view.notes.len();
    let mut out = format!(
        "topic: {} · {last} · {notes} note{}{}\n",
        view.title,
        if notes == 1 { "" } else { "s" },
        if view.tags.is_empty() {
            String::new()
        } else {
            format!(" · tags: {}", view.tags.join(", "))
        }
    );
    for n in &view.notes {
        let day = n.at.get(..10).unwrap_or(&n.at);
        let unverified = !n.unverified.is_empty();
        for l in &n.lines {
            let mut marks = String::new();
            if l.replaced {
                marks.push_str(" (replaced)");
            }
            if unverified && n.unverified.iter().any(|u| l.text.contains(u.as_str())) {
                marks.push_str(" (unverified)");
            }
            out.push_str(&format!("  hint ({day}): {}{marks}\n", l.text));
        }
    }
    out
}

/// Recorta un texto a `max` tokens por líneas enteras.
fn clip(text: &str, max: usize) -> String {
    let mut out = String::new();
    for line in text.lines() {
        if !out.is_empty() && estimate_tokens(&out) + estimate_tokens(line) > max {
            out.push_str("  …\n");
            break;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// Anota lo mostrado en el registro de solo agregar (la corrida lo integra; en caliente no se
/// escribe la base).
fn log_shown(dir: &Path, topics: &[i64], session: &str, now: u64) {
    if topics.is_empty() {
        return;
    }
    let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(EVENTS))
    else {
        return;
    };
    let mut text = String::new();
    for &topic in topics {
        let shown = Shown {
            topic,
            session: session.to_owned(),
            at: now,
        };
        if let Ok(line) = serde_json::to_string(&shown) {
            text.push_str(&line);
            text.push('\n');
        }
    }
    let _ = file.write_all(text.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::sessions::extract::Note;
    use crate::memory::sessions::store;
    use crate::memory::sessions::topics::{JOIN, NewNote, save};
    use crate::test_util::TempPath;

    fn note(title: &str, lines: &[&str], v: [f32; 2], at: &str) -> NewNote {
        let n = (v[0] * v[0] + v[1] * v[1]).sqrt();
        let unit = vec![v[0] / n, v[1] / n];
        NewNote {
            note: Note {
                title: title.into(),
                lines: lines.iter().map(|l| l.to_string()).collect(),
                tags: vec![],
                code: 0,
                unverified: vec![],
            },
            agent: "claude".into(),
            session: "s1".into(),
            at: at.into(),
            offset: 0,
            vector: Some(unit.clone()),
            line_vectors: lines.iter().map(|_| Some(unit.clone())).collect(),
        }
    }

    fn fixture(name: &str) -> TempPath {
        let tmp = TempPath::new(name);
        let mut s = store::Store::open(&tmp.join(DB)).unwrap();
        s.write(|c| {
            let p = store::project_id(c, "/r", true)?.unwrap();
            save(
                c,
                p,
                note(
                    "Base de datos",
                    &["Se propuso `Redis`."],
                    [1.0, 0.0],
                    "2026-12-04T10:00:00Z",
                ),
                JOIN,
            )?;
            save(
                c,
                p,
                note(
                    "Base de datos",
                    &["Se propuso `Redis`, se eligió `SQLite`."],
                    [1.0, 0.0],
                    "2026-12-05T10:00:00Z",
                ),
                JOIN,
            )?;
            save(
                c,
                p,
                note(
                    "Interfaz",
                    &["Queda pendiente el tema oscuro."],
                    [0.0, 1.0],
                    "2026-12-05T11:00:00Z",
                ),
                JOIN,
            )?;
            Ok(())
        })
        .unwrap();
        tmp
    }

    fn ask<'a>(text: &'a str, history: bool) -> Query<'a> {
        Query {
            text,
            project: Some("/r"),
            history,
            session: "agent",
        }
    }

    #[test]
    fn recall_shows_the_current_lines_and_logs_what_it_showed() {
        let tmp = fixture("sess-recall");
        let near = |_: &str| Some(vec![1.0, 0.0]);
        let out = recall(&tmp, &ask("¿qué base usamos?", false), &near, 7);
        assert!(out.starts_with("topic: Base de datos · 2026-12-05 · 1 note\n"));
        assert!(out.contains("hint (2026-12-05): Se propuso `Redis`, se eligió `SQLite`."));
        assert!(!out.contains("Interfaz"));
        // la línea vieja, parecida, quedó reemplazada: solo con historial
        let lines = out.lines().filter(|l| l.contains("hint")).count();
        assert_eq!(lines, 1);
        let full = recall(&tmp, &ask("base", true), &near, 8);
        assert!(full.contains("Se propuso `Redis`. (replaced)"));
        let log = std::fs::read_to_string(tmp.join(EVENTS)).unwrap();
        assert_eq!(log.lines().count(), 2);
    }

    #[test]
    fn without_blink_words_decide_and_nothing_found_says_so() {
        let tmp = fixture("sess-recall-lexical");
        let none = |_: &str| None;
        assert!(recall(&tmp, &ask("tema oscuro", false), &none, 1).contains("Interfaz"));
        assert_eq!(
            recall(&tmp, &ask("kubernetes", false), &none, 1),
            "no session memory for this\n"
        );
        let empty = TempPath::new("sess-recall-empty");
        assert_eq!(
            recall(&empty, &ask("x", false), &none, 1),
            "no session memory yet\n"
        );
    }

    #[test]
    fn the_start_line_names_topics_with_open_items_only() {
        let tmp = fixture("sess-recall-start");
        // «queda» y «todo» dentro de otras palabras no son pendientes
        let mut s = store::Store::open(&tmp.join(DB)).unwrap();
        s.write(|c| {
            let p = store::project_id(c, "/r", true)?.unwrap();
            let line = ["Mejoramos la búsqueda de todos los métodos."];
            save(
                c,
                p,
                note("Búsqueda", &line, [-1.0, 0.0], "2026-12-05T12:00:00Z"),
                JOIN,
            )?;
            Ok(())
        })
        .unwrap();
        drop(s);
        assert_eq!(
            start_line(&tmp, "/r").unwrap(),
            "-- session memory: open items in \"Interfaz\"; run unicorn recall \"<topic>\""
        );
        assert!(start_line(&tmp, "/otro").is_none());
        assert!(start_line(&TempPath::new("sess-recall-none"), "/r").is_none());
    }
}
