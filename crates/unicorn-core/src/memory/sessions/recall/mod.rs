//! La parte en caliente de la memoria de sesiones, sin LLM: `unicorn recall "tema"` busca en
//! los temas guardados (el puntaje de cada punto está en [`super::relevance`], la elección en
//! [`select`] y el texto en [`render`]), y la guía de inicio puede sumar una línea con los temas
//! que tienen algo pendiente. Solo leen `sessions.db`, con una espera corta: si la base falta o
//! está ocupada, no hay salida de memoria. Lo que se muestra es una pista, no una verdad: la
//! etiqueta lo dice.
mod render;
mod select;
#[cfg(test)]
mod tests;

use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension};

use super::lines::{Combined, combined_origins};
use super::relevance::Terms;
use super::run::{DB, EVENTS, Shown};
use super::store::Store;
use super::topics::{self, OPEN_MARKERS};
use crate::calendar;
use crate::memory::recent::{Kind, Recent};
use crate::tokens::estimate_tokens;

/// Espera máxima por la base en caliente.
const BUSY: Duration = Duration::from_millis(20);
/// Puntos completos que muestra `recall` como mucho, por defecto (`[recall] points`).
pub const POINTS: usize = 16;
/// Temas más que nombra con un extracto como mucho, por defecto (`[recall] extracts`).
pub const EXTRACTS: usize = 8;
/// Tope de la línea con los temas del alcance cuando nada responde.
const HERE_TOKENS: usize = 80;
/// Temas que nombra la línea de inicio como mucho.
const START_TOPICS: usize = 3;

/// Qué buscar.
pub struct Query<'a> {
    /// El tema; `None` = lo que se trabajó en el período, de lo más nuevo a lo más viejo.
    pub text: Option<&'a str>,
    /// Período de las notas en días UTC desde 1970 ([`crate::calendar`]), los dos incluidos:
    /// dentro de esos días se busca el contenido, sin precisión de hora.
    pub since: Option<i64>,
    pub until: Option<i64>,
    /// Raíz del proyecto actual: se busca en todos, pero sus temas van primero y los de otro
    /// proyecto dicen de cuál son (así la IA no gasta un turno buscando en otro lado).
    pub project: &'a str,
    /// Sesión del agente que pregunta, si se sabe (para no contar dos veces).
    pub session: &'a str,
    /// Puntos y temas secundarios de la respuesta (`[recall]`).
    pub limits: crate::config::Recall,
}

/// Vector Blink de la consulta (multilingüe); `None` sin motor.
pub type QueryVector<'a> = &'a dyn Fn(&str) -> Option<Vec<f32>>;

/// La respuesta de `recall` en texto (etiquetas en inglés, notas en su idioma). `recent` es la
/// memoria corta del agente: los puntos que ya recibió no se repiten, y los de esta respuesta
/// quedan anotados.
pub fn recall(
    dir: &Path,
    query: &Query,
    vector: QueryVector,
    mut recent: Recent,
    now: u64,
) -> String {
    let Some(store) = Store::open_existing(&dir.join(DB), BUSY) else {
        return "no session memory yet\n".into();
    };
    let vector = query.text.and_then(vector);
    let terms = query.text.map(Terms::new);
    let topics =
        select::topics(store.conn(), query, terms.as_ref(), vector.as_deref()).unwrap_or_default();
    let found = select::select(&topics, &query.limits, &recent);
    if found.main.is_empty() {
        return match found.seen {
            0 => nothing_found(query, &topics),
            _ => render::nothing_new(found.seen_age),
        };
    }
    let out = render::render(&found, &topics, terms.as_ref());
    // un extracto no cuenta como visto ni suma interés: el agente todavía no tiene ese punto
    let points = found.main.iter().flat_map(|g| &g.points);
    let keys: Vec<String> = points.map(|p| select::key(p)).collect();
    recent.remember_keys(Kind::Recalled, keys);
    recent.save();
    let shown: Vec<i64> = found.main.iter().map(|g| g.topic.id).collect();
    log_shown(dir, &shown, query.session, now);
    out
}

/// Sin resultados: con período, lo dice, así la IA sabe que puede ampliarlo; con una consulta,
/// suma los temas que sí hay, así puede pedir uno por su título en vez de adivinar palabras.
fn nothing_found(query: &Query, topics: &[select::Topic]) -> String {
    let what = if query.text.is_some() {
        "no session memory for this"
    } else {
        "no session notes"
    };
    let mut out = if query.since.is_none() && query.until.is_none() {
        format!("{what}\n")
    } else {
        let day = |d: Option<i64>| d.map_or("…".into(), calendar::date);
        format!(
            "{what} between {} and {}\n",
            day(query.since),
            day(query.until)
        )
    };
    if query.text.is_some() {
        out.push_str(&topics_here(topics));
    }
    out
}

/// Los títulos de los temas del proyecto actual (con líneas en el período), del más reciente al
/// más viejo, mientras entren en [`HERE_TOKENS`]; vacío si no hay ninguno.
fn topics_here(topics: &[select::Topic]) -> String {
    let mut here: Vec<&select::Topic> = topics.iter().filter(|t| t.project.is_none()).collect();
    // los puntos de un tema vienen del más nuevo al más viejo
    here.sort_by(|a, b| b.points[0].at.cmp(&a.points[0].at));
    let titles: Vec<&str> = here.iter().map(|t| t.title.as_str()).collect();
    if titles.is_empty() {
        return String::new();
    }
    let mut listed: Vec<&str> = vec![];
    for title in &titles {
        if estimate_tokens(&listed.join(" · ")) + estimate_tokens(title) > HERE_TOKENS {
            break;
        }
        listed.push(title);
    }
    let rest = titles.len() - listed.len();
    let more = if rest > 0 {
        format!(" · … {rest} more")
    } else {
        String::new()
    };
    format!(
        "-- topics here: {}{more} (unicorn recall \"<title>\")\n",
        listed.join(" · ")
    )
}

/// Una línea para la guía de inicio con los temas del proyecto cuya nota más reciente tiene algo
/// pendiente; `None` si no hay (o la base falta o está ocupada).
pub fn start_line(dir: &Path, project: &str) -> Option<String> {
    let store = Store::open_existing(&dir.join(DB), BUSY)?;
    let c = store.conn();
    let mut stmt = c
        .prepare(
            "SELECT t.id, t.title FROM topics t JOIN projects p ON t.project = p.id
             WHERE p.root = ?1 ORDER BY t.updated DESC, t.id DESC LIMIT 50",
        )
        .ok()?;
    let rows: Vec<(i64, String)> = stmt
        .query_map([project], |r| Ok((r.get(0)?, r.get(1)?)))
        .ok()?
        .filter_map(Result::ok)
        .collect();
    let combined = combined_origins(c, None).ok()?;
    let open: Vec<String> = rows
        .into_iter()
        .filter(|(id, _)| {
            latest_note_lines(c, *id, &combined)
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

/// Lo último que se dijo del tema: las líneas de su nota con fecha más reciente o, si ninguna
/// tiene fecha, de la última guardada. Una línea combinada también cuenta en su última fecha.
fn latest_note_lines(
    c: &Connection,
    topic: i64,
    combined: &Combined,
) -> rusqlite::Result<Vec<String>> {
    let Some((note, at)): Option<(i64, String)> = c
        .query_row(
            "SELECT id, at FROM notes WHERE topic = ?1 ORDER BY at DESC, id DESC LIMIT 1",
            [topic],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
    else {
        return Ok(vec![]);
    };
    let mut stmt = c.prepare("SELECT id, note, text FROM lines WHERE topic = ?1 ORDER BY id")?;
    let lines: Vec<(i64, i64, String)> = stmt
        .query_map([topic], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let last = |line: &i64| combined.get(line)?.iter().map(|o| &o.at).max();
    let repeated = lines.iter().filter_map(|(id, ..)| last(id)).max();
    let latest = repeated.map_or(&at, |repeated| repeated.max(&at));
    Ok(lines
        .iter()
        .filter(|(id, from, _)| {
            let in_note = *from == note && at == *latest;
            in_note || (!latest.is_empty() && last(id) == Some(latest))
        })
        .map(|(.., text)| text.clone())
        .collect())
}

/// Anota lo mostrado en el registro de solo agregar (la corrida lo integra; en caliente no se
/// escribe la base).
fn log_shown(dir: &Path, topics: &[i64], session: &str, now: u64) {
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
    crate::memory::batch::append(&dir.join(EVENTS), &text);
}
