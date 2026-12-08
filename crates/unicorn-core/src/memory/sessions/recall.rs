//! La parte en caliente de la memoria de sesiones, sin LLM: `unicorn recall "tema"` busca en
//! los temas guardados con Blink y léxico, y la guía de inicio puede sumar una línea con los
//! temas que tienen algo pendiente. Solo leen `sessions.db`, con una espera corta: si la base
//! falta o está ocupada, no hay salida de memoria. Lo que se muestra es una pista, no una
//! verdad: la etiqueta lo dice.
use std::path::Path;
use std::time::Duration;

use rusqlite::Connection;

use super::run::{DB, EVENTS, Shown};
use super::store::{Store, from_blob, tags_from};
use super::topics::{self, OPEN_MARKERS};
use crate::calendar;
use crate::semantic::dot;
use crate::tokenize::{fold, is_stopword, tokenize};
use crate::tokens::estimate_tokens;

/// Espera máxima por la base en caliente.
const BUSY: Duration = Duration::from_millis(20);
/// Temas que muestra `recall` como mucho, por defecto (`[recall] topics`).
pub const TOP: usize = 3;
/// Tope de la salida, por defecto (`[recall] tokens`).
pub const MAX_TOKENS: usize = 600;
/// Lo mínimo que tiene que quedar del tope para sumar otro tema (encabezado y una línea).
const MIN_TOPIC_TOKENS: usize = 80;
/// Tags del tema en el encabezado.
const HEADER_TAGS: usize = 6;
/// Líneas que muestra de cada tema como mucho: las más pertinentes, así un tema largo no se
/// come el tope y entran otros temas.
const LINES_PER_TOPIC: usize = 5;
/// Puntaje mínimo de una línea (con Blink: 0,7 × similitud + 0,3 × palabras; sin Blink:
/// palabras). Un tema vale lo que su mejor línea.
const MIN_SCORE: f32 = 0.35;
const MIN_LEXICAL: f32 = 0.5;
/// Peso de la similitud frente a las palabras de la consulta presentes en la línea.
const SEMANTIC_WEIGHT: f32 = 0.7;
/// Peso de las palabras de la consulta que están en el título o los tags y no en la línea.
const TOPIC_WORDS: f32 = 0.5;
/// Letras iniciales que bastan para que dos palabras coincidan: «extracción» encuentra
/// «extraer» y «extraction», y «decidimos» encuentra «decidió».
const PREFIX: usize = 5;
/// Palabras de pregunta que no dicen el tema: «cómo quedó el prompt» busca «prompt». Van aquí
/// y no en las stopwords generales porque en el código y en la web sí pueden importar.
const QUESTION_WORDS: &[&str] = &[
    "como", "quedo", "quedaron", "quedamos", "cual", "cuales", "donde", "cuando", "hicimos",
    "dijimos", "sobre", "what", "how", "which", "where", "when", "did", "we", "was", "were",
    "about", "does", "do",
];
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
    /// Raíz del proyecto; `None` = todos.
    pub project: Option<&'a str>,
    /// Con las líneas reemplazadas.
    pub history: bool,
    /// Sesión del agente que pregunta, si se sabe (para no contar dos veces).
    pub session: &'a str,
    /// Temas y tokens de la respuesta (`[recall]`).
    pub limits: crate::config::Recall,
    /// El techo de una salida masiva (`[output]`): una pregunta amplia encuentra muchos temas.
    pub output: crate::config::Output,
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
        return nothing_found(query);
    }
    let rendered: Vec<String> = found.iter().map(render).collect();
    // una pregunta amplia («qué recordás de unicorn») encuentra muchos temas: con un techo
    // masivo entra el índice de los que no se muestran en detalle
    let raw: usize = rendered.iter().map(|r| estimate_tokens(r)).sum();
    let budget = query.output.massive_budget(query.limits.tokens, raw);
    let mut out = String::new();
    let mut shown = Vec::new();
    for (topic, text) in found.iter().zip(&rendered).take(query.limits.topics) {
        // cada tema entra recortado a lo que queda del tope, así aparecen varios
        let left = query.limits.tokens.saturating_sub(estimate_tokens(&out));
        if left < MIN_TOPIC_TOKENS {
            break;
        }
        out.push_str(&clip(text, left));
        shown.push(topic.id);
    }
    let rest: Vec<&Found> = found.iter().filter(|t| !shown.contains(&t.id)).collect();
    out.push_str(&index(&rest, budget.saturating_sub(estimate_tokens(&out))));
    log_shown(dir, &shown, query.session, now);
    out
}

/// Sin resultados: con período, lo dice, así la IA sabe que puede ampliarlo.
fn nothing_found(query: &Query) -> String {
    if query.since.is_none() && query.until.is_none() {
        return "no session memory for this\n".into();
    }
    let what = if query.text.is_some() {
        "no session memory for this"
    } else {
        "no session notes"
    };
    let day = |d: Option<i64>| d.map_or("…".into(), calendar::date);
    format!(
        "{what} between {} and {}\n",
        day(query.since),
        day(query.until)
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
        let last = t.last.get(..10).unwrap_or(&t.last);
        let s = if t.notes == 1 { "" } else { "s" };
        let line = format!("  {} · {last} · {} note{s}\n", t.title, t.notes);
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

/// Un tema encontrado, con las líneas que se muestran.
struct Found {
    id: i64,
    title: String,
    tags: Vec<String>,
    /// Fecha de la nota más nueva del tema.
    last: String,
    notes: usize,
    /// Las más pertinentes, de la más nueva a la más vieja.
    lines: Vec<Line>,
    /// Líneas del tema que no entraron.
    hidden: usize,
}

struct Line {
    note: i64,
    text: String,
    /// Fecha de su nota (`AAAA-MM-DD…`).
    at: String,
    replaced: bool,
    unverified: bool,
    vector: Option<Vec<f32>>,
    score: f32,
}

/// Los temas que responden: por tema o, sin consulta, por fecha.
fn search(c: &Connection, query: &Query, vector: QueryVector) -> rusqlite::Result<Vec<Found>> {
    match query.text {
        Some(text) => by_relevance(c, query, text, vector),
        None => by_date(c, query),
    }
}

/// Los temas que coinciden, del mejor al peor: cada uno vale lo que su línea más pertinente.
fn by_relevance(
    c: &Connection,
    query: &Query,
    text: &str,
    vector: QueryVector,
) -> rusqlite::Result<Vec<Found>> {
    let words: Vec<String> = tokenize(text)
        .into_iter()
        .map(|t| fold(&t))
        .filter(|t| !is_stopword(t) && !QUESTION_WORDS.contains(&t.as_str()))
        .collect();
    let qv = vector(text);
    let mut found = Vec::new();
    for (id, title, tags) in topic_rows(c, query.project)? {
        let mut lines = lines(c, id, query)?;
        let topic_words = fold(&format!("{title} {}", tags.join(" ")));
        let best = score(&mut lines, &words, qv.as_deref(), &topic_words);
        let min = if qv.is_some() && lines.iter().any(|l| l.vector.is_some()) {
            MIN_SCORE
        } else {
            MIN_LEXICAL
        };
        if best >= min {
            found.push((best, topic(id, title, tags, lines, min)));
        }
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    Ok(found.into_iter().map(|(_, f)| f).collect())
}

/// Lo que se trabajó en el período: los temas con líneas en él, del más reciente al más
/// viejo, cada uno con sus líneas más nuevas.
fn by_date(c: &Connection, query: &Query) -> rusqlite::Result<Vec<Found>> {
    let mut found = Vec::new();
    for (id, title, tags) in topic_rows(c, query.project)? {
        let mut lines = lines(c, id, query)?;
        if lines.is_empty() {
            continue;
        }
        // todas valen igual: `topic` deja las más nuevas
        lines.iter_mut().for_each(|l| l.score = 1.0);
        found.push(topic(id, title, tags, lines, 1.0));
    }
    found.sort_by(|a, b| b.last.cmp(&a.last));
    Ok(found)
}

/// Puntúa las líneas contra la consulta y devuelve la mejor.
fn score(lines: &mut [Line], words: &[String], qv: Option<&[f32]>, topic_words: &str) -> f32 {
    let mut best = 0.0f32;
    for line in lines {
        // lo que solo está en el título o los tags vale la mitad: si no, todas las líneas
        // de un tema con muchos tags empatan
        let lexical =
            lexical(words, &fold(&line.text)).max(TOPIC_WORDS * lexical(words, topic_words));
        line.score = match (qv, line.vector.as_deref()) {
            (Some(a), Some(b)) => SEMANTIC_WEIGHT * dot(a, b) + (1.0 - SEMANTIC_WEIGHT) * lexical,
            _ => lexical,
        };
        best = best.max(line.score);
    }
    best
}

/// Los temas del proyecto (o de todos): id, título y tags.
fn topic_rows(
    c: &Connection,
    project: Option<&str>,
) -> rusqlite::Result<Vec<(i64, String, Vec<String>)>> {
    let (sql, filter) = match project {
        Some(root) => (
            "SELECT t.id, t.title, t.tags FROM topics t JOIN projects p ON t.project = p.id
             WHERE p.root = ?1",
            root,
        ),
        None => (
            "SELECT t.id, t.title, t.tags FROM topics t WHERE ?1 = ?1",
            "",
        ),
    };
    let mut stmt = c.prepare(sql)?;
    stmt.query_map([filter], |r| {
        Ok((r.get(0)?, r.get(1)?, tags_from(&r.get::<_, String>(2)?)))
    })?
    .collect()
}

/// Las líneas de un tema (las reemplazadas solo con `history`) dentro del período, de la nota
/// más nueva a la más vieja: si dos líneas se contradicen, la de arriba es la vigente. `notes.at`
/// empieza con `AAAA-MM-DD` en UTC, así que el período se compara como texto contra días
/// enteros: desde el inicio de `since` hasta antes del día siguiente a `until`. Con período, las
/// notas sin fecha quedan afuera.
fn lines(c: &Connection, topic: i64, query: &Query) -> rusqlite::Result<Vec<Line>> {
    let mut stmt = c.prepare(
        "SELECT l.text, l.vector, l.replaced_by IS NOT NULL, n.at, n.unverified, n.id
         FROM lines l JOIN notes n ON l.note = n.id
         WHERE l.topic = ?1 AND (?2 OR l.replaced_by IS NULL)
           AND (?3 IS NULL OR n.at >= ?3) AND (?4 IS NULL OR (n.at < ?4 AND n.at <> ''))
         ORDER BY n.at DESC, l.id",
    )?;
    let from = query.since.map(calendar::date);
    let before = query.until.map(|d| calendar::date(d + 1));
    let params = rusqlite::params![topic, query.history, from, before];
    let rows = stmt.query_map(params, |r| {
        let text: String = r.get(0)?;
        let unverified = tags_from(&r.get::<_, String>(4)?);
        Ok(Line {
            unverified: unverified.iter().any(|u| text.contains(u.as_str())),
            text,
            vector: from_blob(r.get(1)?),
            replaced: r.get(2)?,
            at: r.get(3)?,
            note: r.get(5)?,
            score: 0.0,
        })
    })?;
    rows.collect()
}

/// Arma el tema con sus líneas más pertinentes (las que llegan a `min`), en orden de fecha.
/// Cuenta las notas que tienen alguna línea a la vista.
fn topic(id: i64, title: String, tags: Vec<String>, mut lines: Vec<Line>, min: f32) -> Found {
    let mut notes: Vec<i64> = lines.iter().map(|l| l.note).collect();
    notes.sort_unstable();
    notes.dedup();
    // vienen de la nota más nueva a la más vieja
    let last = lines.first().map(|l| l.at.clone()).unwrap_or_default();
    let total = lines.len();
    lines.retain(|l| l.score >= min);
    // las más pertinentes; `sort_by` es estable, así que a igual puntaje queda la más nueva
    lines.sort_by(|a, b| b.score.total_cmp(&a.score));
    lines.truncate(LINES_PER_TOPIC);
    lines.sort_by(|a, b| b.at.cmp(&a.at));
    Found {
        id,
        title,
        tags,
        last,
        notes: notes.len(),
        hidden: total - lines.len(),
        lines,
    }
}

/// Parte de las palabras de la consulta que aparecen en `text` (ya plegado), por palabra
/// entera o por sus primeras [`PREFIX`] letras.
fn lexical(words: &[String], text: &str) -> f32 {
    if words.is_empty() {
        return 0.0;
    }
    let tokens = tokenize(text);
    let hits = words
        .iter()
        .filter(|w| tokens.iter().any(|t| same_word(w, t)))
        .count();
    hits as f32 / words.len() as f32
}

fn same_word(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    let head = |s: &str| s.chars().take(PREFIX).collect::<String>();
    a.chars().count() >= PREFIX && b.chars().count() >= PREFIX && head(a) == head(b)
}

/// Un tema: título, fecha de la nota más nueva y sus líneas más pertinentes con la fecha de
/// cada nota.
fn render(topic: &Found) -> String {
    let last = topic.last.get(..10).unwrap_or(&topic.last);
    let mut out = format!(
        "topic: {} · {last} · {} note{}{}\n",
        topic.title,
        topic.notes,
        if topic.notes == 1 { "" } else { "s" },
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
        // con la hora: dos notas del mismo día que se contradicen se ordenan solas
        let day = l.at.get(..16).unwrap_or(&l.at).replace('T', " ");
        let mut marks = String::new();
        if l.replaced {
            marks.push_str(" (replaced)");
        }
        if l.unverified {
            marks.push_str(" (unverified)");
        }
        out.push_str(&format!("  hint ({day}): {}{marks}\n", l.text));
    }
    if topic.hidden > 0 {
        let s = if topic.hidden == 1 { "" } else { "s" };
        out.push_str(&format!(
            "  … {} more line{s} in this topic\n",
            topic.hidden
        ));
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
            text: Some(text),
            since: None,
            until: None,
            project: Some("/r"),
            history,
            session: "agent",
            limits: crate::config::Recall::default(),
            output: crate::config::Output::default(),
        }
    }

    #[test]
    fn recall_shows_the_current_lines_and_logs_what_it_showed() {
        let tmp = fixture("sess-recall");
        let near = |_: &str| Some(vec![1.0, 0.0]);
        let out = recall(&tmp, &ask("¿qué base usamos?", false), &near, 7);
        assert!(out.starts_with("topic: Base de datos · 2026-12-05 · 1 note\n"));
        assert!(out.contains("hint (2026-12-05 10:00): Se propuso `Redis`, se eligió `SQLite`."));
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
    fn recall_limits_come_from_the_config() {
        let tmp = fixture("sess-recall-limits");
        let none = |_: &str| None;
        let mut q = ask("base interfaz tema oscuro", false);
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
        let out = recall(&tmp, &ask("unicorn", false), &none, 1);
        let detailed = out.lines().filter(|l| l.starts_with("topic: ")).count();
        assert_eq!(detailed, 3, "{out}");
        assert!(out.contains("-- 77 more topics"), "{out}");
        let listed = out
            .lines()
            .filter(|l| l.contains(" · 2026-12-05 · "))
            .count();
        assert!(listed > 10, "{out}");
        // más que el tope normal, dentro del techo masivo
        let tokens = estimate_tokens(&out);
        assert!((700..=1500).contains(&tokens), "{tokens}\n{out}");
        // una pregunta puntual queda en el tope normal, sin índice
        let small = fixture("sess-recall-narrow");
        let narrow = recall(&small, &ask("tema oscuro", false), &none, 2);
        assert!(
            estimate_tokens(&narrow) <= 600 && !narrow.contains("more topic"),
            "{narrow}"
        );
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
    fn natural_questions_find_the_topic_by_its_words() {
        let tmp = fixture("sess-recall-natural");
        let none = |_: &str| None;
        // «cómo» y «quedó» no cuentan; «decidimos» encuentra «decidió» por el comienzo
        assert!(
            recall(&tmp, &ask("¿cómo quedó el tema oscuro?", false), &none, 1).contains("Interfaz")
        );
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
            &ask("qué decidimos del prompt de extracción", false),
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
        let out = recall(&tmp, &ask("sqlite", false), &none, 1);
        assert!(out.contains("Se eligió `SQLite` para la base."), "{out}");
        assert!(!out.contains("detalle número 3"), "{out}");
        assert!(out.contains("more lines in this topic"), "{out}");
        assert!(out.contains("topic: Tests"), "{out}");
    }

    /// El fixture tiene «Base de datos» el 4 (reemplazada) y el 5 a las 10:00, e «Interfaz» el
    /// 5 a las 11:00.
    fn between<'a>(text: Option<&'a str>, since: Option<&str>, until: Option<&str>) -> Query<'a> {
        let day = |d: Option<&str>| d.map(|d| calendar::parse_date(d).unwrap());
        Query {
            text,
            since: day(since),
            until: day(until),
            ..ask("", false)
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
        // el 4 solo tiene la línea reemplazada: sin historial no hay nada, y un tema sin líneas
        // en el período no aparece ni en el índice
        let mut q = between(Some("base tema oscuro"), None, Some("2026-12-04"));
        assert_eq!(
            recall(&tmp, &q, &none, 1),
            "no session memory for this between … and 2026-12-04\n"
        );
        q.history = true;
        q.text = Some("redis");
        let old = recall(&tmp, &q, &none, 1);
        assert!(old.contains("Se propuso `Redis`. (replaced)"), "{old}");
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
    fn a_note_without_date_only_counts_without_a_period() {
        let tmp = TempPath::new("sess-recall-undated");
        let mut s = store::Store::open(&tmp.join(DB)).unwrap();
        s.write(|c| {
            let p = store::project_id(c, "/r", true)?.unwrap();
            save(
                c,
                p,
                note("Caché", &["Se agregó una caché."], [1.0, 0.0], ""),
                JOIN,
            )?;
            Ok(())
        })
        .unwrap();
        drop(s);
        let none = |_: &str| None;
        assert!(recall(&tmp, &ask("caché", false), &none, 1).contains("Caché"));
        let q = between(Some("caché"), None, Some("2026-12-06"));
        assert!(recall(&tmp, &q, &none, 1).starts_with("no session memory for this between"));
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
