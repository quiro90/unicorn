//! La parte en caliente de la memoria de sesiones, sin LLM: `unicorn recall "tema"` busca en
//! los temas guardados (el puntaje de cada línea está en [`super::relevance`]), y la guía de
//! inicio puede sumar una línea con los temas que tienen algo pendiente. Solo leen
//! `sessions.db`, con una espera corta: si la base falta o está ocupada, no hay salida de
//! memoria. Lo que se muestra es una pista, no una verdad: la etiqueta lo dice.
use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension};

use super::lines::{Combined, combined_origins, is_unverified};
use super::relevance::Terms;
use super::run::{DB, EVENTS, Shown};
use super::store::{Store, from_blob, tags_from};
use super::topics::{self, OPEN_MARKERS};
use crate::budget::take_lines;
use crate::calendar;
use crate::tokens::estimate_tokens;

/// Espera máxima por la base en caliente.
const BUSY: Duration = Duration::from_millis(20);
/// Temas que muestra `recall` como mucho, por defecto (`[recall] topics`).
pub const TOP: usize = 3;
/// Techo indicativo de la salida, por defecto (`[recall] tokens`).
pub const MAX_TOKENS: usize = 1500;
/// Lo mínimo que tiene que quedar del tope para sumar otro tema (encabezado y una línea).
const MIN_TOPIC_TOKENS: usize = 80;
/// Tags del tema en el encabezado.
const HEADER_TAGS: usize = 6;
/// Líneas que muestra de cada tema como mucho cuando se buscan varios temas por relevancia:
/// así un tema largo no se come el techo y entran otros temas.
const LINES_PER_TOPIC: usize = 5;
/// Líneas que muestra cuando se pide un tema por su título (acotado igualmente por el techo
/// indicativo `recall.tokens`).
const LINES_PER_TITLE_TOPIC: usize = 25;
/// Tope de la línea con los temas del alcance cuando nada responde.
const HERE_TOKENS: usize = 80;
/// Temas que nombra la línea de inicio como mucho.
const START_TOPICS: usize = 3;

/// Qué buscar.
pub struct Query<'a> {
    /// El tema; `None` = lo que se trabajó en el período, del tema más reciente al más viejo.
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
    /// Temas y techo indicativo de tokens de la respuesta (`[recall]`).
    pub limits: crate::config::Recall,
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
        return nothing_found(store.conn(), query);
    }
    let rendered: Vec<String> = found.iter().map(render).collect();
    let ceiling = query.limits.tokens;
    let mut out = String::new();
    let mut shown = Vec::new();
    for (topic, text) in found.iter().zip(&rendered).take(query.limits.topics) {
        let used = estimate_tokens(&out);
        if !out.is_empty() && ceiling.saturating_sub(used) < MIN_TOPIC_TOKENS {
            break;
        }
        let left = ceiling.saturating_sub(used);
        out.push_str(&clip(text, left));
        shown.push(topic.id);
    }
    let rest: Vec<&Found> = found.iter().filter(|t| !shown.contains(&t.id)).collect();
    // con el techo consumido el índice igual nombra algunos: sin títulos no se puede pedir uno
    let left = ceiling
        .saturating_sub(estimate_tokens(&out))
        .max(HERE_TOKENS);
    out.push_str(&index(&rest, left));
    log_shown(dir, &shown, query.session, now);
    out
}

/// Sin resultados: con período, lo dice, así la IA sabe que puede ampliarlo; con una consulta,
/// suma los temas que sí hay, así puede pedir uno por su título en vez de adivinar palabras.
fn nothing_found(c: &Connection, query: &Query) -> String {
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
        out.push_str(&topics_here(c, query));
    }
    out
}

/// Los títulos de los temas del proyecto actual (con líneas en el período), del más reciente al
/// más viejo, mientras entren en [`HERE_TOKENS`]; vacío si no hay ninguno.
fn topics_here(c: &Connection, query: &Query) -> String {
    let titles: Vec<String> = by_date(c, query)
        .unwrap_or_default()
        .into_iter()
        .filter(|t| t.project.is_none())
        .map(|t| t.title)
        .collect();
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

/// Los temas que también coinciden y no se mostraron en detalle, uno por línea mientras entren
/// en `tokens`: la IA ve qué más hay y pide uno con `recall "título"`.
fn index(rest: &[&Found], tokens: usize) -> String {
    if rest.is_empty() {
        return String::new();
    }
    let mut out = format!(
        "-- {} more topic{} (unicorn recall \"<title>\" for one):\n",
        rest.len(),
        if rest.len() == 1 { "" } else { "s" }
    );
    let mut listed = 0;
    for t in rest {
        let last = short_date(&t.last);
        let s = if t.notes == 1 { "" } else { "s" };
        let line = format!(
            "  {} · {last} · {} note{s}{}\n",
            t.title,
            t.notes,
            project_mark(t)
        );
        if estimate_tokens(&out) + estimate_tokens(&line) > tokens {
            break;
        }
        out.push_str(&line);
        listed += 1;
    }
    if listed < rest.len() {
        out.push_str(&format!("  … {} more\n", rest.len() - listed));
    }
    out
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

/// Un tema guardado, sin sus líneas.
struct TopicRow {
    id: i64,
    title: String,
    tags: Vec<String>,
    /// Raíz de su proyecto si no es el actual.
    project: Option<String>,
}

/// Un tema encontrado, con las líneas que se muestran.
struct Found {
    id: i64,
    title: String,
    tags: Vec<String>,
    /// Raíz de su proyecto si no es el actual.
    project: Option<String>,
    /// Fecha de la nota más nueva del tema.
    last: String,
    notes: usize,
    /// Las que se muestran, de la más nueva a la más vieja.
    lines: Vec<Line>,
    /// Líneas del tema que no entraron.
    hidden: usize,
    pick: Pick,
}

/// Cómo se eligieron las líneas de un tema.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pick {
    /// Las que responden a la consulta.
    Relevance,
    /// Las más nuevas: la consulta nombra el tema, o no hay consulta.
    Newest,
}

struct Line {
    note: i64,
    text: String,
    /// La última vez que se dijo dentro del período (`AAAA-MM-DD…`), o vacía si se desconoce.
    at: String,
    /// Todas sus fechas, de la más nueva a la más vieja: varias si se combinó con otras iguales.
    dates: Vec<String>,
    unverified: bool,
    vector: Option<Vec<f32>>,
    /// Cuánto responde a la consulta; `None` si no responde.
    score: Option<f32>,
}

impl Line {
    fn rank(&self) -> f32 {
        self.score.unwrap_or(0.0)
    }
}

/// Los temas que responden: por tema o, sin consulta, por fecha. Los del proyecto actual van
/// primero; el orden de cada modo se conserva dentro de cada grupo (`sort_by_key` es estable).
fn search(c: &Connection, query: &Query, vector: QueryVector) -> rusqlite::Result<Vec<Found>> {
    let mut found = match query.text {
        Some(text) => by_relevance(c, query, text, vector)?,
        None => by_date(c, query)?,
    };
    found.sort_by_key(|t| t.project.is_some());
    Ok(found)
}

/// Los temas que coinciden, del mejor al peor: cada uno vale lo que su línea más pertinente.
fn by_relevance(
    c: &Connection,
    query: &Query,
    text: &str,
    vector: QueryVector,
) -> rusqlite::Result<Vec<Found>> {
    let terms = Terms::new(text);
    let qv = vector(text);
    let combined = combined_origins(c, None)?;
    let mut found = Vec::new();
    for row in topic_rows(c, query.project)? {
        let mut lines = lines(c, row.id, query, &combined)?;
        let scorer = terms.for_topic(&row.title, &row.tags, qv.as_deref());
        let pick = if scorer.is_the_title() {
            Pick::Newest
        } else {
            Pick::Relevance
        };
        for line in &mut lines {
            let vector = line.vector.as_deref();
            line.score = match pick {
                Pick::Newest => Some(scorer.score(&line.text, vector)),
                Pick::Relevance => scorer.line(&line.text, vector),
            };
        }
        let best = lines.iter().filter_map(|l| l.score).reduce(f32::max);
        if let Some(best) = best {
            let max_lines = match pick {
                Pick::Newest => LINES_PER_TITLE_TOPIC,
                Pick::Relevance => LINES_PER_TOPIC,
            };
            found.push((best, topic(row, lines, pick, max_lines)));
        }
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    Ok(found.into_iter().map(|(_, f)| f).collect())
}

/// Lo que se trabajó en el período: los temas con líneas en él, del más reciente al más
/// viejo, cada uno con sus líneas más nuevas.
fn by_date(c: &Connection, query: &Query) -> rusqlite::Result<Vec<Found>> {
    let combined = combined_origins(c, None)?;
    let mut found = Vec::new();
    for row in topic_rows(c, query.project)? {
        let mut lines = lines(c, row.id, query, &combined)?;
        if lines.is_empty() {
            continue;
        }
        lines.iter_mut().for_each(|l| l.score = Some(1.0));
        // por período importan todos los temas, así que ninguno se extiende
        found.push(topic(row, lines, Pick::Newest, LINES_PER_TOPIC));
    }
    found.sort_by(|a, b| b.last.cmp(&a.last));
    Ok(found)
}

/// Los temas de todos los proyectos; los de `current` sin raíz.
fn topic_rows(c: &Connection, current: &str) -> rusqlite::Result<Vec<TopicRow>> {
    let mut stmt = c.prepare(
        "SELECT t.id, t.title, t.tags, p.root FROM topics t JOIN projects p ON t.project = p.id",
    )?;
    stmt.query_map([], |r| {
        let root: String = r.get(3)?;
        Ok(TopicRow {
            id: r.get(0)?,
            title: r.get(1)?,
            tags: tags_from(&r.get::<_, String>(2)?),
            project: (root != current).then_some(root),
        })
    })?
    .collect()
}

/// Las líneas de un tema dentro del período, de la más nueva a la más vieja, para mostrar cómo
/// evolucionó. Las fechas empiezan con `AAAA-MM-DD` en UTC, así que el período se compara como
/// texto contra días enteros: desde el inicio de `since` hasta antes del día siguiente a `until`.
/// Una línea entra si alguna de sus fechas cae en el período; con período, lo que no tiene fecha
/// queda afuera.
fn lines(
    c: &Connection,
    topic: i64,
    query: &Query,
    combined: &Combined,
) -> rusqlite::Result<Vec<Line>> {
    let from = query.since.map(calendar::date);
    let before = query.until.map(|d| calendar::date(d + 1));
    let inside = |at: &str| {
        from.as_deref().is_none_or(|from| at >= from)
            && before
                .as_deref()
                .is_none_or(|before| !at.is_empty() && at < before)
    };
    let mut stmt = c.prepare(
        "SELECT l.id, l.text, l.vector, n.at, l.unverified, n.unverified, n.id
         FROM lines l JOIN notes n ON l.note = n.id
         WHERE l.topic = ?1 ORDER BY n.id DESC, l.id",
    )?;
    let mut rows = stmt.query([topic])?;
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        let mut dates = vec![r.get(3)?];
        let others = combined.get(&r.get(0)?).into_iter().flatten();
        dates.extend(others.map(|o| o.at.clone()));
        dates.sort_unstable_by(|a, b| b.cmp(a));
        dates.dedup();
        let Some(at) = dates.iter().find(|at| inside(at)).cloned() else {
            continue;
        };
        let text: String = r.get(1)?;
        out.push(Line {
            unverified: is_unverified(r.get(4)?, &text, &tags_from(&r.get::<_, String>(5)?)),
            text,
            vector: from_blob(r.get(2)?),
            at,
            dates,
            note: r.get(6)?,
            score: None,
        });
    }
    // estable: a igual fecha, la nota guardada después va primero
    out.sort_by(|a, b| b.at.cmp(&a.at));
    Ok(out)
}

/// Arma el tema con las líneas que se muestran, en orden de fecha. Un tema chico va entero: lo
/// que no responde igual da contexto, y esconder dos líneas invita a salir a buscarlas. Uno
/// grande muestra [`LINES_PER_TOPIC`] líneas: las mejor puntuadas o las más nuevas, según
/// `pick`. Cuenta las notas del tema.
fn topic(row: TopicRow, mut lines: Vec<Line>, pick: Pick, max_lines: usize) -> Found {
    let mut notes: Vec<i64> = lines.iter().map(|l| l.note).collect();
    notes.sort_unstable();
    notes.dedup();
    // vienen de la más nueva a la más vieja
    let last = lines.first().map(|l| l.at.clone()).unwrap_or_default();
    let total = lines.len();
    if total > max_lines {
        if pick == Pick::Relevance {
            lines.retain(|l| l.score.is_some());
            // `sort_by` es estable: a igual puntaje queda la más nueva
            lines.sort_by(|a, b| b.rank().total_cmp(&a.rank()));
        }
        lines.truncate(max_lines);
    }
    lines.sort_by(|a, b| b.at.cmp(&a.at));
    Found {
        id: row.id,
        title: row.title,
        tags: row.tags,
        project: row.project,
        last,
        notes: notes.len(),
        hidden: total - lines.len(),
        lines,
        pick,
    }
}

/// Un tema: título, fecha de la nota más nueva y sus líneas más pertinentes con la fecha de
/// cada nota.
fn render(topic: &Found) -> String {
    let last = short_date(&topic.last);
    let mut out = format!(
        "topic: {} · {last} · {} note{}{}{}\n",
        topic.title,
        topic.notes,
        if topic.notes == 1 { "" } else { "s" },
        project_mark(topic),
        if topic.tags.is_empty() {
            String::new()
        } else {
            let tags: Vec<&str> = topic
                .tags
                .iter()
                .take(HEADER_TAGS)
                .map(String::as_str)
                .collect();
            format!(" · tags: {}", tags.join(", "))
        }
    );
    for l in &topic.lines {
        // con la hora: dos notas del mismo día muestran el orden en que ocurrieron
        let mut days: Vec<String> = l.dates.iter().map(|at| line_date(at)).collect();
        days.dedup();
        let day = days.join(", ");
        let mark = if l.unverified { " (unverified)" } else { "" };
        out.push_str(&format!("  hint ({day}): {}{mark}\n", l.text));
    }
    if topic.hidden > 0 {
        let s = if topic.hidden == 1 { "" } else { "s" };
        // las elegidas por la consulta dejan afuera las más nuevas: el título las trae
        let newest = match topic.pick {
            Pick::Relevance => format!(" (unicorn recall \"{}\" shows its newest)", topic.title),
            Pick::Newest => String::new(),
        };
        out.push_str(&format!(
            "  … {} more line{s} in this topic{newest}\n",
            topic.hidden
        ));
    }
    out
}

fn short_date(at: &str) -> &str {
    if at.is_empty() {
        "unknown date"
    } else {
        at.get(..10).unwrap_or(at)
    }
}

fn line_date(at: &str) -> String {
    if at.is_empty() {
        "unknown date".to_owned()
    } else {
        at.get(..16).unwrap_or(at).replace('T', " ")
    }
}

/// ` · project: RAÍZ` si el tema es de otro proyecto; vacío si es del actual.
fn project_mark(topic: &Found) -> String {
    topic
        .project
        .as_deref()
        .map_or(String::new(), |root| format!(" · project: {root}"))
}

/// Recorta un texto al techo indicativo `max` tokens por líneas enteras, sin partir una línea
/// por la mitad.
fn clip(text: &str, max: usize) -> String {
    let taken = take_lines(text.lines(), max);
    let mut out = taken.text;
    if taken.lines < text.lines().count() {
        out.push_str("  …\n");
    }
    out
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
            block: None,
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

    fn ask<'a>(text: &'a str) -> Query<'a> {
        Query {
            text: Some(text),
            since: None,
            until: None,
            project: "/r",
            session: "agent",
            limits: crate::config::Recall::default(),
        }
    }

    #[test]
    fn a_combined_line_shows_every_date_and_enters_by_any_of_them() {
        use crate::memory::sessions::duplicates;
        let tmp = TempPath::new("sess-recall-combined");
        let mut s = store::Store::open(&tmp.join(DB)).unwrap();
        s.write(|c| {
            let p = store::project_id(c, "/r", true)?.unwrap();
            for (day, line) in [
                ("02", "Falta medir la caché."),
                ("04", "Se descartó."),
                ("09", "Falta medir la caché."),
            ] {
                let at = format!("2026-12-{day}T10:00:00Z");
                save(c, p, note("Caché", &[line], [1.0, 0.0], &at), JOIN)?;
            }
            Ok(())
        })
        .unwrap();
        let found = duplicates::analyze(s.conn()).unwrap();
        let chosen = [found.groups[0].fingerprint.clone()];
        s.write(|c| duplicates::combine(c, &chosen)).unwrap();
        // se repitió después de la reversión: sigue siendo lo último que se dijo
        assert!(start_line(&tmp, "/r").is_some());
        let none = |_: &str| None;
        let mut query = ask("caché");
        let out = recall(&tmp, &query, &none, 1);
        let combined = "hint (2026-12-09 10:00, 2026-12-02 10:00): Falta medir la caché.";
        assert!(out.contains(combined), "{out}");
        let reversal = out.find("Se descartó.").unwrap();
        assert!(out.find(combined).unwrap() < reversal, "{out}");
        for (since, until, order) in [
            ("2026-12-09", None, 1),
            ("2026-12-01", Some("2026-12-05"), 2),
        ] {
            query.since = calendar::parse_day(since, 0);
            query.until = until.and_then(|d| calendar::parse_day(d, 0));
            let out = recall(&tmp, &query, &none, 1);
            let at = out.lines().position(|l| l.contains(combined));
            assert_eq!(at, Some(order), "{out}");
        }
    }

    #[test]
    fn recall_shows_the_full_evolution_and_logs_what_it_showed() {
        let tmp = fixture("sess-recall");
        let near = |_: &str| Some(vec![1.0, 0.0]);
        let out = recall(&tmp, &ask("¿qué base usamos?"), &near, 7);
        assert!(out.starts_with("topic: Base de datos · 2026-12-05 · 2 notes\n"));
        assert!(out.contains("hint (2026-12-05 10:00): Se propuso `Redis`, se eligió `SQLite`."));
        assert!(out.contains("hint (2026-12-04 10:00): Se propuso `Redis`."));
        assert!(!out.contains("Interfaz"));
        assert!(!out.contains("(replaced)"));
        let lines = out.lines().filter(|l| l.contains("hint")).count();
        assert_eq!(lines, 2);
        let log = std::fs::read_to_string(tmp.join(EVENTS)).unwrap();
        assert_eq!(log.lines().count(), 1);
    }

    #[test]
    fn recall_limits_come_from_the_config() {
        let tmp = fixture("sess-recall-limits");
        let none = |_: &str| None;
        let mut q = ask("base interfaz tema oscuro");
        let both = recall(&tmp, &q, &none, 1);
        q.limits.topics = 1;
        let one = recall(&tmp, &q, &none, 2);
        let topics = |out: &str| out.lines().filter(|l| l.starts_with("topic: ")).count();
        assert!(
            topics(&both) >= topics(&one),
            "{both}
---
{one}"
        );
        assert_eq!(topics(&one), 1, "{one}");
    }

    #[test]
    fn a_broad_question_lists_the_other_topics_within_a_higher_ceiling() {
        let tmp = TempPath::new("sess-recall-broad");
        let mut s = store::Store::open(&tmp.join(DB)).unwrap();
        s.write(|c| {
            let p = store::project_id(c, "/r", true)?.unwrap();
            for i in 0..80 {
                // un vector propio por tema, así no se juntan
                let mut v = vec![0.0f32; 80];
                v[i] = 1.0;
                let lines: Vec<String> = (0..5)
                    .map(|k| format!("Unicorn decision {i}.{k}: the module {i} keeps its own cache and limits."))
                    .collect();
                let mut n = note(&format!("Unicorn area {i}"), &[], [1.0, 0.0], "2026-12-05T10:00:00Z");
                n.note.lines = lines;
                n.vector = Some(v.clone());
                n.line_vectors = (0..5).map(|_| Some(v.clone())).collect();
                save(c, p, n, JOIN)?;
            }
            Ok(())
        })
        .unwrap();
        drop(s);
        let none = |_: &str| None;
        let out = recall(&tmp, &ask("unicorn"), &none, 1);
        let detailed = out.lines().filter(|l| l.starts_with("topic: ")).count();
        assert_eq!(detailed, 3, "{out}");
        assert!(out.contains("-- 77 more topics"), "{out}");
        let listed = out
            .lines()
            .filter(|l| l.contains(" · 2026-12-05 · "))
            .count();
        assert!(listed > 10, "{out}");
        // dentro del techo indicativo de 1500 tokens (margen para cerrar limpio por línea)
        let tokens = estimate_tokens(&out);
        assert!((700..=1600).contains(&tokens), "{tokens}\n{out}");
        // una pregunta puntual queda en el tope normal, sin índice
        let small = fixture("sess-recall-narrow");
        let narrow = recall(&small, &ask("tema oscuro"), &none, 2);
        assert!(
            estimate_tokens(&narrow) <= 600 && !narrow.contains("more topic"),
            "{narrow}"
        );
    }

    #[test]
    fn a_period_lists_every_topic_and_a_title_extends_one() {
        let tmp = TempPath::new("sess-recall-title-and-period");
        let mut s = store::Store::open(&tmp.join(DB)).unwrap();
        s.write(|c| {
            let p = store::project_id(c, "/r", true)?.unwrap();
            let lines: Vec<String> = (0..12).map(|i| format!("Cache decision {i}.")).collect();
            let mut n = note("Cache", &[], [1.0, 0.0], "2026-12-05T10:00:00Z");
            n.note.lines = lines;
            n.line_vectors = (0..12).map(|_| Some(vec![1.0, 0.0])).collect();
            save(c, p, n, JOIN)?;
            Ok(())
        })
        .unwrap();
        drop(s);
        let none = |_: &str| None;
        let listed = |out: &str| out.matches("Cache decision").count();
        let by_title = recall(&tmp, &ask("cache"), &none, 1);
        assert_eq!(listed(&by_title), 12, "{by_title}");
        let mut period = ask("");
        period.text = None;
        period.since = calendar::parse_day("2026-12-01", 0);
        let by_period = recall(&tmp, &period, &none, 2);
        assert_eq!(listed(&by_period), LINES_PER_TOPIC, "{by_period}");
    }

    /// [`fixture`] más un tema de otro proyecto que responde a lo mismo que «Base de datos».
    fn fixture_with_other_project(name: &str) -> TempPath {
        let tmp = fixture(name);
        let mut s = store::Store::open(&tmp.join(DB)).unwrap();
        s.write(|c| {
            let other = store::project_id(c, "/otro", true)?.unwrap();
            let lines = &["La base de facturas es `SQL Server`."];
            save(
                c,
                other,
                note("Facturas", lines, [1.0, 0.0], "2026-12-06T10:00:00Z"),
                JOIN,
            )
        })
        .unwrap();
        tmp
    }

    #[test]
    fn other_projects_come_after_the_current_one_and_say_which() {
        let tmp = fixture_with_other_project("sess-recall-projects");
        let near = |_: &str| Some(vec![1.0, 0.0]);
        let out = recall(&tmp, &ask("¿qué base usamos?"), &near, 1);
        let current = out.find("topic: Base de datos · 2026-12-05 · 2 notes\n");
        let other = out.find("topic: Facturas · 2026-12-06 · 1 note · project: /otro\n");
        assert!(
            matches!((current, other), (Some(a), Some(b)) if a < b),
            "{out}"
        );
        // sin respuesta, «topics here» nombra solo los del proyecto actual
        let none = |_: &str| None;
        let nothing = recall(&tmp, &ask("kubernetes"), &none, 1);
        assert!(
            nothing.contains("topics here: Interfaz · Base de datos ("),
            "{nothing}"
        );
    }

    #[test]
    fn the_index_names_topics_even_when_the_ceiling_is_used_up() {
        let tmp = fixture_with_other_project("sess-recall-index");
        let near = |_: &str| Some(vec![1.0, 0.0]);
        let mut query = ask("¿qué base usamos?");
        query.limits = crate::config::Recall {
            topics: 1,
            tokens: MIN_TOPIC_TOKENS,
        };
        let out = recall(&tmp, &query, &near, 1);
        assert!(
            out.contains("  Facturas · 2026-12-06 · 1 note · project: /otro\n"),
            "{out}"
        );
    }

    #[test]
    fn without_blink_words_decide_and_nothing_found_says_so() {
        let tmp = fixture("sess-recall-lexical");
        let none = |_: &str| None;
        assert!(recall(&tmp, &ask("tema oscuro"), &none, 1).contains("Interfaz"));
        // sin respuesta, los temas que hay: la IA puede pedir uno por su título
        assert_eq!(
            recall(&tmp, &ask("kubernetes"), &none, 1),
            "no session memory for this\n\
             -- topics here: Interfaz · Base de datos (unicorn recall \"<title>\")\n"
        );
        let empty = TempPath::new("sess-recall-empty");
        assert_eq!(
            recall(&empty, &ask("x"), &none, 1),
            "no session memory yet\n"
        );
    }

    #[test]
    fn natural_questions_find_the_topic_by_its_words() {
        let tmp = fixture("sess-recall-natural");
        let none = |_: &str| None;
        // «cómo» y «quedó» no cuentan; «decidimos» encuentra «decidió» por el comienzo
        assert!(recall(&tmp, &ask("¿cómo quedó el tema oscuro?"), &none, 1).contains("Interfaz"));
        let mut s = store::Store::open(&tmp.join(DB)).unwrap();
        s.write(|c| {
            let p = store::project_id(c, "/r", true)?.unwrap();
            let line = ["Se decidió el prompt de extracción en Markdown."];
            save(
                c,
                p,
                note("Prompt", &line, [-1.0, 0.0], "2026-12-05T12:00:00Z"),
                JOIN,
            )?;
            Ok(())
        })
        .unwrap();
        drop(s);
        let out = recall(
            &tmp,
            &ask("qué decidimos del prompt de extracción"),
            &none,
            1,
        );
        assert!(out.starts_with("topic: Prompt"), "{out}");
    }

    #[test]
    fn a_long_topic_shows_only_its_relevant_lines_and_leaves_room_for_others() {
        let tmp = TempPath::new("sess-recall-long");
        let mut s = store::Store::open(&tmp.join(DB)).unwrap();
        s.write(|c| {
            let p = store::project_id(c, "/r", true)?.unwrap();
            // un tema largo: muchas líneas que no tienen que ver y una que sí
            let mut lines: Vec<String> = (0..20)
                .map(|i| format!("Se habló del detalle número {i} de la instalación."))
                .collect();
            lines.push("Se eligió `SQLite` para la base.".into());
            let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
            save(
                c,
                p,
                note("General", &refs, [1.0, 0.0], "2026-12-05T10:00:00Z"),
                JOIN,
            )?;
            let other = ["La base de pruebas usa `SQLite` en memoria."];
            save(
                c,
                p,
                note("Tests", &other, [0.0, 1.0], "2026-12-05T11:00:00Z"),
                JOIN,
            )?;
            Ok(())
        })
        .unwrap();
        drop(s);
        let none = |_: &str| None;
        let out = recall(&tmp, &ask("sqlite"), &none, 1);
        assert!(out.contains("Se eligió `SQLite` para la base."), "{out}");
        assert!(!out.contains("detalle número 3"), "{out}");
        assert!(
            out.contains("more lines in this topic (unicorn recall \"General\" shows its newest)"),
            "{out}"
        );
        assert!(out.contains("topic: Tests"), "{out}");
    }

    #[test]
    fn naming_the_topic_brings_it_whole_even_without_similar_lines() {
        let tmp = fixture("sess-recall-title");
        // la consulta no se parece a ninguna línea: decide el título
        let far = |_: &str| Some(vec![-1.0, 0.0]);
        let out = recall(&tmp, &ask("Interfaz"), &far, 1);
        assert!(out.starts_with("topic: Interfaz"), "{out}");
        assert!(out.contains("Queda pendiente el tema oscuro."), "{out}");
        assert!(!out.contains("Base de datos"), "{out}");
    }

    #[test]
    fn a_topic_named_by_its_title_does_not_outrank_a_line_that_answers() {
        let tmp = TempPath::new("sess-recall-title-rank");
        let mut s = store::Store::open(&tmp.join(DB)).unwrap();
        s.write(|c| {
            let p = store::project_id(c, "/r", true)?.unwrap();
            let bump = ["Se subió el número en los metadatos."];
            save(c, p, note("Versión", &bump, [0.0, 1.0], "2026-12-06"), JOIN)?;
            let answer = ["La versión final es 0.5.9."];
            save(
                c,
                p,
                note("Pruebas", &answer, [1.0, 0.0], "2026-12-05"),
                JOIN,
            )?;
            Ok(())
        })
        .unwrap();
        drop(s);
        let near = |_: &str| Some(vec![1.0, 0.0]);
        let out = recall(&tmp, &ask("versión 0.5.9"), &near, 1);
        let topics: Vec<&str> = out.lines().filter(|l| l.starts_with("topic: ")).collect();
        assert!(topics[0].starts_with("topic: Pruebas"), "{out}");
        assert!(
            topics.iter().any(|t| t.starts_with("topic: Versión")),
            "{out}"
        );
    }

    #[test]
    fn a_small_topic_shows_all_its_lines() {
        let tmp = TempPath::new("sess-recall-small");
        let mut s = store::Store::open(&tmp.join(DB)).unwrap();
        s.write(|c| {
            let p = store::project_id(c, "/r", true)?.unwrap();
            let lines = [
                "Decisión: lotes de 40 porque con 80 se agotaba la memoria.",
                "Exportación: CSV para el importador contable.",
                "Otras decisiones: interfaz azul; reuniones los martes.",
            ];
            save(c, p, note("Faro", &lines, [1.0, 0.0], "2026-12-08"), JOIN)?;
            Ok(())
        })
        .unwrap();
        drop(s);
        let none = |_: &str| None;
        // «lote» encuentra «lotes» y el tema sale entero, sin «more lines»
        let out = recall(&tmp, &ask("lote"), &none, 1);
        assert_eq!(
            out.lines().filter(|l| l.contains("hint")).count(),
            3,
            "{out}"
        );
        assert!(!out.contains("more line"), "{out}");
    }

    #[test]
    fn with_a_period_nothing_found_lists_only_its_topics() {
        let tmp = fixture("sess-recall-here");
        let none = |_: &str| None;
        let q = between(Some("kubernetes"), None, Some("2026-12-03"));
        assert_eq!(
            recall(&tmp, &q, &none, 1),
            "no session memory for this between … and 2026-12-03\n"
        );
        let q = between(Some("kubernetes"), None, Some("2026-12-04"));
        let out = recall(&tmp, &q, &none, 1);
        assert!(out.contains("-- topics here: Base de datos ("), "{out}");
        let q = between(Some("kubernetes"), Some("2026-12-05"), None);
        let out = recall(&tmp, &q, &none, 1);
        assert!(
            out.contains("-- topics here: Interfaz · Base de datos"),
            "{out}"
        );
    }

    /// El fixture tiene «Base de datos» el 4 y el 5 a las 10:00, e «Interfaz» el 5 a las 11:00.
    fn between<'a>(text: Option<&'a str>, since: Option<&str>, until: Option<&str>) -> Query<'a> {
        let day = |d: Option<&str>| d.map(|d| calendar::parse_date(d).unwrap());
        Query {
            text,
            since: day(since),
            until: day(until),
            ..ask("")
        }
    }

    #[test]
    fn a_period_keeps_only_the_lines_of_its_days() {
        let tmp = fixture("sess-recall-period");
        let none = |_: &str| None;
        let q = between(Some("base sqlite"), Some("2026-12-05"), None);
        assert!(recall(&tmp, &q, &none, 1).contains("SQLite"));
        // `until` cuenta el día entero, sin importar la hora
        let q = between(Some("tema oscuro"), None, Some("2026-12-05"));
        assert!(recall(&tmp, &q, &none, 1).contains("Interfaz"));
        let q = between(Some("base tema oscuro"), None, Some("2026-12-03"));
        assert_eq!(
            recall(&tmp, &q, &none, 1),
            "no session memory for this between … and 2026-12-03\n"
        );
        let q = between(Some("redis"), None, Some("2026-12-04"));
        let old = recall(&tmp, &q, &none, 1);
        assert!(
            old.contains("hint (2026-12-04 10:00): Se propuso `Redis`.\n"),
            "{old}"
        );
        assert!(!old.contains("SQLite"), "{old}");
    }

    #[test]
    fn without_a_query_the_period_lists_its_topics_newest_first() {
        let tmp = fixture("sess-recall-by-date");
        let none = |_: &str| None;
        let q = between(None, Some("2026-12-05"), Some("2026-12-05"));
        let out = recall(&tmp, &q, &none, 1);
        let topics: Vec<&str> = out.lines().filter(|l| l.starts_with("topic: ")).collect();
        assert_eq!(topics.len(), 2, "{out}");
        assert!(topics[0].starts_with("topic: Interfaz"), "{out}");
        assert!(!out.contains("(replaced)"), "{out}");
        let empty = between(None, Some("2026-12-07"), None);
        assert_eq!(
            recall(&tmp, &empty, &none, 1),
            "no session notes between 2026-12-07 and …\n"
        );
    }

    #[test]
    fn a_note_without_date_shows_as_unknown_and_only_counts_without_a_period() {
        let tmp = TempPath::new("sess-recall-undated");
        let mut s = store::Store::open(&tmp.join(DB)).unwrap();
        s.write(|c| {
            let p = store::project_id(c, "/r", true)?.unwrap();
            for text in [
                "Se implementó la caché.",
                "Se descartó.",
                "Se implementó la caché.",
            ] {
                save(c, p, note("Caché", &[text], [1.0, 0.0], ""), JOIN)?;
            }
            Ok(())
        })
        .unwrap();
        drop(s);
        let none = |_: &str| None;
        let out = recall(&tmp, &ask("caché"), &none, 1);
        assert!(
            out.starts_with("topic: Caché · unknown date · 3 notes\n"),
            "{out}"
        );
        assert_eq!(
            out.lines()
                .filter(|l| l.contains("hint (unknown date):"))
                .count(),
            3,
            "{out}"
        );
        let q_until = between(Some("caché"), None, Some("2026-12-06"));
        assert!(recall(&tmp, &q_until, &none, 1).starts_with("no session memory for this between"));
        let q_since = between(Some("caché"), Some("2026-12-01"), None);
        assert!(recall(&tmp, &q_since, &none, 1).starts_with("no session memory for this between"));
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

    #[test]
    fn identical_vectors_across_dates_keep_every_step_of_the_evolution() {
        let tmp = TempPath::new("sess-recall-evolution");
        let mut s = store::Store::open(&tmp.join(DB)).unwrap();
        s.write(|c| {
            let p = store::project_id(c, "/r", true)?.unwrap();
            // orden de ingesta inverso y vectores idénticos
            for (at, text) in [
                ("2026-12-09T10:00:00Z", "Se implementó la caché."),
                ("2026-12-04T10:00:00Z", "Se descartó."),
                ("2026-12-02T10:00:00Z", "Se implementó la caché."),
            ] {
                save(c, p, note("Caché", &[text], [1.0, 0.0], at), JOIN)?;
            }
            Ok(())
        })
        .unwrap();
        drop(s);
        let near = |_: &str| Some(vec![1.0, 0.0]);
        let out = recall(&tmp, &ask("caché"), &near, 1);
        assert_eq!(
            out.lines().filter(|l| l.contains("hint")).count(),
            3,
            "{out}"
        );
        assert!(out.contains("2026-12-09 10:00): Se implementó la caché."));
        assert!(out.contains("2026-12-04 10:00): Se descartó."));
        assert!(out.contains("2026-12-02 10:00): Se implementó la caché."));

        // también recuperables filtrando por rango de fechas
        let mid = between(Some("caché"), Some("2026-12-03"), Some("2026-12-09"));
        let mid_out = recall(&tmp, &mid, &near, 2);
        assert_eq!(
            mid_out.lines().filter(|l| l.contains("hint")).count(),
            2,
            "{mid_out}"
        );
        assert!(mid_out.contains("2026-12-09 10:00): Se implementó la caché."));
        assert!(mid_out.contains("2026-12-04 10:00): Se descartó."));
    }

    #[test]
    fn start_line_only_checks_the_most_recent_note_of_each_topic() {
        let tmp = TempPath::new("sess-recall-start-latest");
        let mut s = store::Store::open(&tmp.join(DB)).unwrap();
        s.write(|c| {
            let p = store::project_id(c, "/r", true)?.unwrap();
            let mut old = note(
                "Caché",
                &["Queda pendiente invalidar entradas."],
                [1.0, 0.0],
                "2026-12-02T10:00:00Z",
            );
            old.line_vectors = vec![Some(vec![0.0, 1.0])];
            save(c, p, old, JOIN)?;
            save(
                c,
                p,
                note(
                    "Caché",
                    &["La invalidación quedó resuelta."],
                    [1.0, 0.0],
                    "2026-12-05T10:00:00Z",
                ),
                JOIN,
            )?;
            Ok(())
        })
        .unwrap();
        drop(s);
        // no avisa al iniciar, pero recall sigue mostrando ambas notas
        assert_eq!(start_line(&tmp, "/r"), None);
        let both = recall(&tmp, &ask("Caché"), &|_| None, 1);
        assert!(
            both.contains("Queda pendiente invalidar entradas."),
            "{both}"
        );
        assert!(both.contains("La invalidación quedó resuelta."), "{both}");

        // si una nota posterior reabre un pendiente, vuelve a avisar
        let mut s = store::Store::open(&tmp.join(DB)).unwrap();
        s.write(|c| {
            let p = store::project_id(c, "/r", false)?.unwrap();
            save(
                c,
                p,
                note(
                    "Caché",
                    &["Falta cubrir el caso concurrente."],
                    [1.0, 0.0],
                    "2026-12-08T10:00:00Z",
                ),
                JOIN,
            )?;
            // tema sin ninguna fecha: usa la última nota guardada
            save(
                c,
                p,
                note("Migración", &["Pendiente revisar."], [0.0, 1.0], ""),
                JOIN,
            )?;
            save(
                c,
                p,
                note("Migración", &["Se completó."], [0.0, 1.0], ""),
                JOIN,
            )?;
            Ok(())
        })
        .unwrap();
        drop(s);
        assert_eq!(
            start_line(&tmp, "/r").unwrap(),
            "-- session memory: open items in \"Caché\"; run unicorn recall \"<topic>\""
        );
    }
}
