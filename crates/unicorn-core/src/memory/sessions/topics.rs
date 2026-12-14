//! Temas, sin LLM: cada nota se suma al tema más parecido del proyecto (vector Blink y tags en
//! común) o abre uno nuevo. Todas las líneas se conservan como historia consultable; nunca se
//! ocultan ni reemplazan por similitud. También calcula el interés de cada tema y la limpieza
//! cuando la base pasa su tope.
use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use super::extract::Note;
use super::lines::{Origin, combined_origins, is_unverified};
use super::store::{self, from_blob, tags_from, tags_to, to_blob};
use crate::semantic::dot;
use crate::tokenize::fold;

/// Peso del vector frente a los tags en común al elegir el tema de una nota.
const SEMANTIC_WEIGHT: f32 = 0.7;
/// Puntaje desde el que una nota se suma a un tema existente. Medido con `sessions-eval`
/// (bench/dev/sesiones.md): las uniones correctas dieron 0,60–0,77 y las de conversaciones
/// distintas 0,53 y 0,57; con 0,5 se armaban temas «cajón de sastre».
pub const JOIN: f32 = 0.6;
/// Bloques del proyecto en los que un evento pierde la mitad de su peso.
const HALF_LIFE: f64 = 200.0;
/// Interés mínimo de un tema con decisiones o pendientes.
const FLOOR: f64 = 1.0;
/// Lo más que suma que `recall` lo muestre, por muchas veces que sea (menos que usarlo o ampliarlo).
const MAX_RETRIEVED: f64 = 1.0;
/// Topes de las etiquetas de una nota. Las líneas no tienen tope: son el contenido, y cortarlas
/// pierde en qué quedó la idea. La brevedad se pide en el prompt.
pub(super) const MAX_TITLE: usize = 200;
const MAX_TAGS: usize = 12;
/// Tags que junta un tema como mucho.
const MAX_TOPIC_TAGS: usize = 30;

/// Comienzos de palabra (sin tildes ni mayúsculas) de una línea que da piso al tema: una
/// decisión o algo pendiente, en los idiomas en que suelen escribir los modelos. Son prefijos
/// para que entren conjugaciones y plurales («decidimos», «pendientes», «faltan»). No van
/// `queda` («quedó resuelto»; «queda pendiente» ya entra) ni `todo` («todo anda»).
const KEEP_MARKERS: [&str; 9] = [
    "decid", "eligi", "elegi", "acord", "chose", "agreed", "pendient", "pending", "falt",
];
/// Las que marcan algo pendiente (la línea de inicio solo avisa de esto).
pub const OPEN_MARKERS: [&str; 3] = ["pendient", "pending", "falt"];

/// Qué le pasó a un tema; cada tipo cuenta una vez por tema y sesión.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Una nota nueva se sumó al tema o lo creó.
    Extended,
    /// `recall` lo mostró y poco después se amplió.
    Used,
    /// `recall` lo mostró.
    Retrieved,
}

impl Event {
    fn name(self) -> &'static str {
        match self {
            Event::Extended => "extended",
            Event::Used => "used",
            Event::Retrieved => "retrieved",
        }
    }

    fn weight(name: &str) -> f64 {
        match name {
            "extended" => 2.0,
            "used" => 1.5,
            "retrieved" => 0.3,
            _ => 0.0,
        }
    }
}

/// Una nota lista para guardar, con de dónde salió y sus vectores.
#[derive(Debug, Clone)]
pub struct NewNote {
    pub note: Note,
    /// El bloque del que salió: su primer mensaje, que no está en ningún otro. `None` si no se sabe.
    pub block: Option<i64>,
    pub agent: String,
    pub session: String,
    /// Primera fecha conocida del bloque (vacía si ninguna intervención tenía fecha).
    pub at: String,
    pub offset: u64,
    pub vector: Option<Vec<f32>>,
    /// Uno por línea de la nota.
    pub line_vectors: Vec<Option<Vec<f32>>>,
}

/// Lo que pasó al guardar una nota.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Saved {
    pub topic: i64,
    /// Puntaje con el que se unió a un tema existente; `None` si abrió uno.
    pub joined: Option<f32>,
}

/// Guarda la nota en el tema que corresponde del proyecto y registra el evento de ampliación.
pub fn save(c: &Connection, project: i64, mut new: NewNote, join: f32) -> Result<Saved> {
    clamp_labels(&mut new.note);
    let tags = normalized(&new.note.tags);
    let best = candidates(c, project)?
        .into_iter()
        .map(|t| (t.id, score(new.vector.as_deref(), &tags, &t)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .filter(|(_, s)| *s >= join);
    let topic = match best {
        Some((id, _)) => id,
        None => {
            c.execute(
                "INSERT INTO topics(project, title, tags, updated) VALUES(?1, ?2, '[]', ?3)",
                params![project, new.note.title, new.at],
            )?;
            c.last_insert_rowid()
        }
    };
    c.execute(
        "INSERT INTO notes(topic, block, title, tags, unverified, agent, session, at, offset, vector)
         VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            topic,
            new.block,
            new.note.title,
            tags_to(&new.note.tags),
            tags_to(&new.note.unverified),
            new.agent,
            new.session,
            new.at,
            new.offset as i64,
            to_blob(new.vector.as_deref())
        ],
    )?;
    let note = c.last_insert_rowid();
    add_lines(c, topic, note, &new)?;
    refresh_topic(c, topic, &tags, &new.at)?;
    let now = store::clock(c, project)?;
    record(c, topic, Event::Extended, &new.session, now, 0)?;
    Ok(Saved {
        topic,
        joined: best.map(|(_, s)| s),
    })
}

/// Anota un evento (una vez por tema, tipo y sesión). `at` en segundos Unix.
pub fn record(
    c: &Connection,
    topic: i64,
    event: Event,
    session: &str,
    clock: i64,
    at: u64,
) -> Result<()> {
    c.execute(
        "INSERT INTO events(topic, kind, session, clock, at) VALUES(?1, ?2, ?3, ?4, ?5)
         ON CONFLICT DO NOTHING",
        params![topic, event.name(), session, clock, at as i64],
    )?;
    Ok(())
}

/// Momento (segundos Unix) en que `recall` mostró el tema por última vez, si lo mostró.
pub fn last_retrieved(c: &Connection, topic: i64) -> Result<Option<u64>> {
    Ok(c.query_row(
        "SELECT MAX(at) FROM events WHERE topic = ?1 AND kind = 'retrieved'",
        [topic],
        |r| r.get::<_, Option<i64>>(0),
    )
    .optional()?
    .flatten()
    .map(|a| a as u64))
}

/// Interés del tema cuando el reloj del proyecto marca `now`: cada evento pesa menos cuanto
/// más bloques del proyecto pasaron, con un piso si menciona alguna decisión o pendiente.
pub fn interest(c: &Connection, topic: i64, now: i64) -> Result<f64> {
    let mut stmt = c.prepare("SELECT kind, clock FROM events WHERE topic = ?1")?;
    let rows = stmt.query_map([topic], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
    })?;
    let (mut total, mut retrieved) = (0.0, 0.0);
    for row in rows {
        let (kind, clock) = row?;
        let age = (now - clock).max(0) as f64;
        let value = Event::weight(&kind) * 0.5f64.powf(age / HALF_LIFE);
        if kind == Event::Retrieved.name() {
            retrieved += value;
        } else {
            total += value;
        }
    }
    // mostrarlo muchas veces sin usarlo no lo pone por encima de uno usado o ampliado otra vez
    total += retrieved.min(MAX_RETRIEVED);
    Ok(if has_floor(c, topic)? {
        total.max(FLOOR)
    } else {
        total
    })
}

/// `true` si alguna línea del tema menciona una decisión o algo pendiente.
pub fn has_floor(c: &Connection, topic: i64) -> Result<bool> {
    Ok(lines(c, topic)?.iter().any(|l| mentions(l, &KEEP_MARKERS)))
}

/// `true` si alguna palabra de `text` (sin tildes ni mayúsculas) empieza con una de las marcas.
/// Por palabra y no por subcadena: `queda` no debe encontrarse en «búsqueda».
pub fn mentions(text: &str, markers: &[&str]) -> bool {
    fold(text)
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| markers.iter().any(|m| word.starts_with(m)))
}

/// Líneas de un tema, de la nota más nueva a la más vieja.
pub fn lines(c: &Connection, topic: i64) -> Result<Vec<String>> {
    let mut stmt = c.prepare(
        "SELECT l.text FROM lines l JOIN notes n ON l.note = n.id
         WHERE l.topic = ?1 ORDER BY n.at DESC, n.id DESC, l.id",
    )?;
    let rows = stmt.query_map([topic], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Si los temas pasaron el 90 % de `budget` (bytes), borra los de menos interés (los sin piso
/// antes) hasta bajar al 75 %. Devuelve cuántos temas borró. El registro de lo ya leído no cuenta:
/// borrar temas no lo achica, y por grande que sea no tiene que llevárselos.
pub fn cleanup(c: &Connection, budget: u64) -> Result<usize> {
    let limit = budget as f64 * 0.90;
    // medir el registro recorre la base: solo si el total puede pasarse
    if (store::size_bytes(c)? as f64) < limit {
        return Ok(0);
    }
    let registry = store::registry_bytes(c)?;
    let used = || -> Result<f64> { Ok(store::size_bytes(c)?.saturating_sub(registry) as f64) };
    if used()? < limit {
        return Ok(0);
    }
    let target = budget as f64 * 0.75;
    let mut ranked = Vec::new();
    {
        let mut stmt =
            c.prepare("SELECT t.id, p.clock FROM topics t JOIN projects p ON t.project = p.id")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?;
        for row in rows {
            let (id, now) = row?;
            ranked.push((has_floor(c, id)?, interest(c, id, now)?, id));
        }
    }
    // sin piso primero; dentro de cada grupo, el de menos interés
    ranked.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut removed = 0;
    for (_, _, id) in ranked {
        if used()? <= target {
            break;
        }
        store::forget_topic(c, id)?;
        removed += 1;
    }
    Ok(removed)
}

// ---- detalles ----

/// Un tema guardado, para elegir dónde va una nota.
struct Candidate {
    id: i64,
    tags: Vec<String>,
    vector: Option<Vec<f32>>,
}

fn candidates(c: &Connection, project: i64) -> Result<Vec<Candidate>> {
    let mut stmt = c.prepare("SELECT id, tags, vector FROM topics WHERE project = ?1")?;
    let rows = stmt.query_map([project], |r| {
        Ok(Candidate {
            id: r.get(0)?,
            tags: tags_from(&r.get::<_, String>(1)?),
            vector: from_blob(r.get(2)?),
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Vector y tags en común (sobre los tags de la nota); sin vectores, solo tags.
fn score(vector: Option<&[f32]>, tags: &[String], topic: &Candidate) -> f32 {
    let shared = if tags.is_empty() {
        0.0
    } else {
        tags.iter().filter(|t| topic.tags.contains(t)).count() as f32 / tags.len() as f32
    };
    match (vector, topic.vector.as_deref()) {
        (Some(a), Some(b)) => SEMANTIC_WEIGHT * dot(a, b) + (1.0 - SEMANTIC_WEIGHT) * shared,
        _ => shared,
    }
}

/// Inserta las líneas de la nota conservando toda la secuencia histórica del tema.
fn add_lines(c: &Connection, topic: i64, note: i64, new: &NewNote) -> Result<()> {
    for (i, text) in new.note.lines.iter().enumerate() {
        let vector = new.line_vectors.get(i).cloned().flatten();
        c.execute(
            "INSERT INTO lines(note, topic, text, vector) VALUES(?1, ?2, ?3, ?4)",
            params![note, topic, text, to_blob(vector.as_deref())],
        )?;
    }
    Ok(())
}

/// Tags acumulados, fecha y vector del tema después de sumarle una nota.
fn refresh_topic(c: &Connection, topic: i64, tags: &[String], at: &str) -> Result<()> {
    let mut all = tags_from(&c.query_row(
        "SELECT tags FROM topics WHERE id = ?1",
        [topic],
        |r| r.get::<_, String>(0),
    )?);
    for t in tags {
        if !all.contains(t) && all.len() < MAX_TOPIC_TAGS {
            all.push(t.clone());
        }
    }
    c.execute(
        "UPDATE topics SET tags = ?2, updated = MAX(updated, ?3) WHERE id = ?1",
        params![topic, tags_to(&all), at],
    )?;
    refresh_vector(c, topic)
}

/// Vector del tema: el promedio (normalizado) de los de sus notas. Lo usan la corrida y las
/// correcciones del Manager (`edit`).
pub(super) fn refresh_vector(c: &Connection, topic: i64) -> Result<()> {
    let vectors: Vec<Vec<f32>> = {
        let mut stmt =
            c.prepare("SELECT vector FROM notes WHERE topic = ?1 AND vector IS NOT NULL")?;
        let rows = stmt.query_map([topic], |r| Ok(from_blob(r.get(0)?)))?;
        rows.filter_map(|r| r.ok().flatten()).collect()
    };
    c.execute(
        "UPDATE topics SET vector = ?2 WHERE id = ?1",
        params![topic, to_blob(centroid(&vectors).as_deref())],
    )?;
    Ok(())
}

/// Promedio de vectores de norma 1, vuelto a norma 1 (para comparar con `dot`).
fn centroid(vectors: &[Vec<f32>]) -> Option<Vec<f32>> {
    let first = vectors.first()?;
    let dims = first.len();
    let mut sum = vec![0.0f32; dims];
    for v in vectors.iter().filter(|v| v.len() == dims) {
        for (s, x) in sum.iter_mut().zip(v) {
            *s += x;
        }
    }
    let norm = dot(&sum, &sum).sqrt();
    (norm > 0.0).then(|| sum.iter().map(|x| x / norm).collect())
}

fn normalized(tags: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in tags {
        let t = fold(t.trim());
        if !t.is_empty() && !out.contains(&t) {
            out.push(t);
        }
    }
    out
}

fn clamp_labels(note: &mut Note) {
    cut(&mut note.title, MAX_TITLE);
    note.tags.truncate(MAX_TAGS);
}

/// Recorta `s` a `max` caracteres (no bytes). Lo usan `clamp_labels` y las correcciones (`edit`).
pub(super) fn cut(s: &mut String, max: usize) {
    if let Some((i, _)) = s.char_indices().nth(max) {
        s.truncate(i);
    }
}

/// Vista de un tema para `recall` y el Manager.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TopicView {
    pub id: i64,
    pub title: String,
    pub tags: Vec<String>,
    pub notes: Vec<NoteView>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct NoteView {
    pub id: i64,
    pub at: String,
    pub agent: String,
    pub session: String,
    pub unverified: Vec<String>,
    pub lines: Vec<LineView>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct LineView {
    pub id: i64,
    pub text: String,
    /// Tiene un fragmento que no está en la conversación.
    pub unverified: bool,
    /// Otras veces que se dijo lo mismo: las que aportaron las líneas que se combinaron con esta.
    pub also: Vec<Origin>,
}

/// Un tema con sus notas (la más nueva primero) y todas sus líneas.
pub fn view(c: &Connection, topic: i64) -> Result<Option<TopicView>> {
    let Some((title, tags)) = c
        .query_row(
            "SELECT title, tags FROM topics WHERE id = ?1",
            [topic],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        )
        .optional()?
    else {
        return Ok(None);
    };
    let mut notes = Vec::new();
    let mut stmt = c.prepare(
        "SELECT id, at, agent, session, unverified FROM notes WHERE topic = ?1 ORDER BY at DESC, id DESC",
    )?;
    let rows = stmt.query_map([topic], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
        ))
    })?;
    let mut also = combined_origins(c, Some(topic))?;
    let mut lines_stmt =
        c.prepare("SELECT id, text, unverified FROM lines WHERE note = ?1 ORDER BY id")?;
    for row in rows {
        let (id, at, agent, session, unverified) = row?;
        let unverified = tags_from(&unverified);
        let shown: Vec<LineView> = lines_stmt
            .query_map([id], |r| {
                let (id, text): (i64, String) = (r.get(0)?, r.get(1)?);
                Ok(LineView {
                    unverified: is_unverified(r.get(2)?, &text, &unverified),
                    also: also.remove(&id).unwrap_or_default(),
                    id,
                    text,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        if shown.is_empty() {
            continue;
        }
        notes.push(NoteView {
            id,
            at,
            agent,
            session,
            unverified,
            lines: shown,
        });
    }
    Ok(Some(TopicView {
        id: topic,
        title,
        tags: tags_from(&tags),
        notes,
    }))
}

// `edit` usa los mismos ayudantes para armar su base de prueba
#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::test_util::TempPath;

    pub(in super::super) fn unit(x: [f32; 2]) -> Option<Vec<f32>> {
        let n = (x[0] * x[0] + x[1] * x[1]).sqrt();
        Some(vec![x[0] / n, x[1] / n])
    }

    /// Una nota con su vector y uno por línea (`None`: sin vectores).
    pub(in super::super) fn new(
        title: &str,
        lines: &[&str],
        tags: &[&str],
        v: Option<[f32; 2]>,
        session: &str,
    ) -> NewNote {
        NewNote {
            note: Note {
                title: title.into(),
                lines: lines.iter().map(|l| l.to_string()).collect(),
                tags: tags.iter().map(|t| t.to_string()).collect(),
                ..Note::default()
            },
            block: None,
            agent: "claude".into(),
            session: session.into(),
            // las sesiones de prueba («s1», «s2») van en orden
            at: format!("2026-12-05T10:00:{session}Z"),
            offset: 0,
            vector: v.and_then(unit),
            line_vectors: lines.iter().map(|_| v.and_then(unit)).collect(),
        }
    }

    pub(in super::super) fn store(name: &str) -> (TempPath, store::Store, i64) {
        let tmp = TempPath::new(name);
        let mut s = store::Store::open(&tmp.join("sessions.db")).unwrap();
        let p = s
            .write(|c| Ok(store::project_id(c, "/r", true)?.unwrap()))
            .unwrap();
        (tmp, s, p)
    }

    #[test]
    fn a_similar_note_joins_and_preserves_every_line() {
        let (_tmp, mut s, p) = store("sess-topics-join");
        let mut first = new(
            "Interfaz",
            &["Se propuso `egui`.", "Tema oscuro pendiente."],
            &["ui"],
            Some([1.0, 0.0]),
            "s1",
        );
        first.line_vectors[1] = unit([0.0, 1.0]);
        let first = s.write(|c| save(c, p, first, JOIN)).unwrap();
        assert!(first.joined.is_none());
        let second = new(
            "UI",
            &["Se eligió `egui`."],
            &["UI"],
            Some([0.97, 0.1]),
            "s2",
        );
        let second = s.write(|c| save(c, p, second, JOIN)).unwrap();
        assert_eq!(second.topic, first.topic);
        assert_eq!(
            lines(s.conn(), first.topic).unwrap(),
            vec![
                "Se eligió `egui`.",
                "Se propuso `egui`.",
                "Tema oscuro pendiente.",
            ]
        );
        let v = view(s.conn(), first.topic).unwrap().unwrap();
        assert_eq!(v.notes.len(), 2);
        assert_eq!(v.notes[1].lines.len(), 2);
        assert_eq!(v.tags, vec!["ui"]);
        // otra cosa abre otro tema
        let other = new(
            "Release",
            &["Se subió `v0.4.3`."],
            &["git"],
            Some([0.0, 1.0]),
            "s2",
        );
        let other = s.write(|c| save(c, p, other, JOIN)).unwrap();
        assert_ne!(other.topic, first.topic);
    }

    #[test]
    fn ingestion_order_keeps_all_lines_ordered_newest_first() {
        let (_tmp, mut s, p) = store("sess-topics-order");
        let newer = new(
            "Modelo",
            &["Se descartó `E2B`."],
            &[],
            Some([1.0, 0.0]),
            "s2",
        );
        let newer = s.write(|c| save(c, p, newer, JOIN)).unwrap();
        let older = new(
            "Modelo",
            &["`E2B` queda como opción liviana."],
            &[],
            Some([1.0, 0.0]),
            "s1",
        );
        s.write(|c| save(c, p, older, JOIN)).unwrap();
        assert_eq!(
            lines(s.conn(), newer.topic).unwrap(),
            vec!["Se descartó `E2B`.", "`E2B` queda como opción liviana."]
        );
        let all = view(s.conn(), newer.topic).unwrap().unwrap();
        assert_eq!(all.notes.len(), 2);
    }

    #[test]
    fn markers_match_the_start_of_a_word_not_any_substring() {
        for yes in [
            "Se decidió `SQLite`.",
            "Quedan pendientes los tests.",
            "Falta medir el tope.",
            "We chose egui.",
        ] {
            assert!(mentions(yes, &KEEP_MARKERS), "{yes}");
        }
        for no in [
            "Mejorar la búsqueda.",
            "Todos los métodos andan.",
            "Quedó resuelto.",
            "Se propuso `Redis`.",
        ] {
            assert!(!mentions(no, &KEEP_MARKERS), "{no}");
        }
        assert!(mentions("Quedan pendientes los tests.", &OPEN_MARKERS));
        assert!(!mentions("Se decidió `SQLite`.", &OPEN_MARKERS));
    }

    #[test]
    fn interest_counts_once_per_session_decays_with_activity_and_has_a_floor() {
        let (_tmp, mut s, p) = store("sess-topics-interest");
        let active = s
            .write(|c| {
                save(
                    c,
                    p,
                    new("A", &["Se decidió SQLite."], &[], None, "s1"),
                    JOIN,
                )
            })
            .unwrap()
            .topic;
        s.write(|c| {
            // el mismo evento en la misma sesión no suma otra vez
            record(c, active, Event::Extended, "s1", 0, 0)?;
            assert!((interest(c, active, 0)? - 2.0).abs() < 1e-9);
            // 200 bloques del proyecto después vale la mitad; nunca baja del piso
            assert!((interest(c, active, 200)? - 1.0).abs() < 1e-9);
            assert!((interest(c, active, 5000)? - FLOOR).abs() < 1e-9);
            record(c, active, Event::Used, "s1", 0, 0)?;
            Ok(())
        })
        .unwrap();
        // mostrarlo muchas veces no supera a ampliarlo y usarlo
        let shown = s
            .write(|c| save(c, p, new("B", &["Charla."], &[], None, "s1"), 2.0))
            .unwrap()
            .topic;
        s.write(|c| {
            for i in 0..20 {
                record(c, shown, Event::Retrieved, &format!("r{i}"), 0, 100)?;
            }
            assert!(!has_floor(c, shown)?);
            assert!(interest(c, shown, 0)? < interest(c, active, 0)?);
            assert_eq!(last_retrieved(c, shown)?, Some(100));
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn cleanup_keeps_a_topic_with_a_decision() {
        let (_tmp, mut s, p) = store("sess-topics-cleanup");
        let keep = s
            .write(|c| {
                save(
                    c,
                    p,
                    new("Base", &["Se decidió `SQLite`."], &[], None, "s1"),
                    JOIN,
                )
            })
            .unwrap()
            .topic;
        let filler = "x".repeat(390);
        let lines: Vec<&str> = std::iter::repeat_n(filler.as_str(), 30).collect();
        for i in 0..40 {
            // umbral imposible: cada nota abre su tema
            s.write(|c| {
                save(
                    c,
                    p,
                    new(&format!("Charla {i}"), &lines, &[], None, "s1"),
                    2.0,
                )
            })
            .unwrap();
        }
        let size = store::size_bytes(s.conn()).unwrap();
        let removed = s.write(|c| cleanup(c, size)).unwrap();
        assert!(removed > 0);
        let registry = store::registry_bytes(s.conn()).unwrap();
        let topics = store::size_bytes(s.conn()).unwrap() - registry;
        assert!(topics as f64 <= size as f64 * 0.75);
        assert!(view(s.conn(), keep).unwrap().is_some());
    }

    #[test]
    fn a_big_registry_of_read_messages_does_not_remove_topics() {
        let (_tmp, mut s, p) = store("sess-topics-registry");
        let note = new("Base", &["Se usa WAL."], &[], None, "s1");
        let topic = s.write(|c| save(c, p, note, JOIN)).unwrap().topic;
        s.write(|c| {
            let sql = "INSERT INTO messages(project, agent, origin_session, role, hash, session_occurrence)
                       VALUES(?1, 'claude', ?2, 'user', 0, 1)";
            let mut insert = c.prepare(sql)?;
            for _ in 0..500 {
                insert.execute(params![p, "s".repeat(400)])?;
            }
            Ok(())
        })
        .unwrap();
        let size = store::size_bytes(s.conn()).unwrap();
        assert!(store::registry_bytes(s.conn()).unwrap() > size / 2);
        assert_eq!(s.write(|c| cleanup(c, size)).unwrap(), 0);
        assert!(view(s.conn(), topic).unwrap().is_some());
    }

    #[test]
    fn lines_are_saved_whole_and_only_labels_are_clamped() {
        let (_tmp, mut s, p) = store("sess-topics-whole");
        let long = format!("{} y quedó decidido.", "á".repeat(900));
        let lines = vec![long.as_str(); 50];
        let title = "t".repeat(500);
        let tags: Vec<String> = (0..20).map(|i| format!("tag{i}")).collect();
        let tags: Vec<&str> = tags.iter().map(String::as_str).collect();
        let n = new(&title, &lines, &tags, Some([1.0, 0.0]), "s1");
        let topic = s.write(|c| save(c, p, n, JOIN)).unwrap().topic;
        let v = view(s.conn(), topic).unwrap().unwrap();
        assert_eq!(v.title.chars().count(), MAX_TITLE);
        assert_eq!(v.tags.len(), MAX_TAGS);
        assert_eq!(v.notes[0].lines.len(), 50);
        assert!(v.notes[0].lines.iter().all(|l| l.text == long));
        let sql = "SELECT COUNT(*) FROM lines WHERE vector IS NOT NULL";
        let with_vector: i64 = s.conn().query_row(sql, [], |r| r.get(0)).unwrap();
        assert_eq!(with_vector, 50);
    }
}
