//! Qué puntos responden a una consulta de `recall` y cuáles se muestran. Un punto es una línea
//! de la memoria: una idea completa. Se eligen entre todos los temas, del más al menos
//! pertinente, y recién después se agrupan por tema para leerlos.
use std::collections::HashSet;

use rusqlite::Connection;

use super::Query;
use crate::calendar;
use crate::config::Recall;
use crate::memory::recent::{Kind, Recent};
use crate::memory::sessions::lines::{Combined, combined_origins, is_unverified};
use crate::memory::sessions::relevance::Terms;
use crate::memory::sessions::store::{from_blob, tags_from};

/// Puntos que se muestran del tema que la consulta nombra por su título exacto.
pub(super) const POINTS_PER_TITLE: usize = 25;
/// Temas de otros proyectos que van primero entre los secundarios: los del actual ya tienen los
/// puntos completos, y sin este lugar un proyecto grande taparía lo resuelto en otro.
pub(super) const OTHER_PROJECTS: usize = 3;

/// Un tema guardado, con sus puntos del período.
pub(super) struct Topic {
    pub id: i64,
    pub title: String,
    pub tags: Vec<String>,
    /// Raíz de su proyecto si no es el actual.
    pub project: Option<String>,
    /// De lo más nuevo a lo más viejo; nunca vacío.
    pub points: Vec<Point>,
    /// La consulta es su título.
    exact: bool,
}

pub(super) struct Point {
    pub id: i64,
    pub text: String,
    /// La última vez que se dijo dentro del período (`AAAA-MM-DD…`), o vacía si se desconoce.
    pub at: String,
    /// Todas sus fechas, de la más nueva a la más vieja: varias si se combinó con otras iguales.
    pub dates: Vec<String>,
    pub unverified: bool,
    vector: Option<Vec<f32>>,
    /// Su lugar frente a los demás; `None` si no responde.
    rank: Option<f32>,
}

/// Un tema con los puntos que se muestran completos.
pub(super) struct Group<'a> {
    pub topic: &'a Topic,
    /// De lo más nuevo a lo más viejo, para leer cómo evolucionó.
    pub points: Vec<&'a Point>,
    /// Puntos del tema que el agente no tiene: ni en esta respuesta ni en una reciente.
    pub more: usize,
}

/// Lo que se muestra y lo que queda afuera.
#[derive(Default)]
pub(super) struct Selection<'a> {
    pub main: Vec<Group<'a>>,
    /// Temas que también responden y no tienen puntos en `main`, con el mejor de cada uno.
    pub secondary: Vec<(&'a Topic, &'a Point)>,
    /// Temas que responden y ni siquiera se nombran.
    pub unnamed: usize,
    /// Puntos que responden pero este agente ya recibió hace poco, y hace cuántos segundos
    /// recibió el último.
    pub seen: usize,
    pub seen_age: u64,
}

/// Los temas con puntos en el período; con consulta, cada punto con su puntaje.
pub(super) fn topics(
    c: &Connection,
    query: &Query,
    terms: Option<&Terms>,
    vector: Option<&[f32]>,
) -> rusqlite::Result<Vec<Topic>> {
    let combined = combined_origins(c, None)?;
    let mut out = rows(c, query.project)?;
    for topic in &mut out {
        topic.points = points(c, topic.id, query, &combined)?;
        match (terms, query.text) {
            (Some(terms), Some(text)) => rank(topic, terms, text, vector),
            // por período importan todos, y el orden es la fecha
            _ => topic.points.iter_mut().for_each(|p| p.rank = Some(0.0)),
        }
    }
    out.retain(|t| !t.points.is_empty());
    Ok(out)
}

fn rank(topic: &mut Topic, terms: &Terms, text: &str, vector: Option<&[f32]>) {
    topic.exact = terms.are_the_title(text, &topic.title);
    if topic.exact {
        // responde entero, y su orden es la fecha
        topic.points.iter_mut().for_each(|p| p.rank = Some(0.0));
        return;
    }
    let scorer = terms.for_topic(&topic.title, &topic.tags, vector);
    for p in &mut topic.points {
        p.rank = scorer.evaluate(&p.text, p.vector.as_deref());
    }
}

/// Elige los puntos que se muestran. El tema pedido por su título va primero, con sus puntos más
/// nuevos; después, los del proyecto actual y los demás, por pertinencia (o por fecha si no hay
/// consulta). Lo que el agente ya recibió deja su lugar al siguiente que responde.
pub(super) fn select<'a>(topics: &'a [Topic], limits: &Recall, recent: &Recent) -> Selection<'a> {
    let mut out = Selection::default();
    let mut candidates: Vec<(&Topic, &Point)> = Vec::new();
    for topic in topics {
        for point in topic.points.iter().filter(|p| p.rank.is_some()) {
            match age(recent, point) {
                Some(age) => {
                    out.seen_age = if out.seen == 0 {
                        age
                    } else {
                        out.seen_age.min(age)
                    };
                    out.seen += 1;
                }
                None => candidates.push((topic, point)),
            }
        }
    }
    let order = |p: &Point| p.rank.unwrap_or(0.0);
    candidates.sort_by(|(t, p), (u, q)| {
        (!t.exact, t.project.is_some())
            .cmp(&(!u.exact, u.project.is_some()))
            .then_with(|| order(q).total_cmp(&order(p)))
            .then_with(|| q.at.cmp(&p.at))
    });
    let titled = candidates.iter().take_while(|(t, _)| t.exact).count();
    let shown = limits.points.max(titled.min(POINTS_PER_TITLE));
    let rest = candidates.split_off(shown.min(candidates.len()));
    for (topic, point) in candidates {
        match out.main.iter_mut().find(|g| g.topic.id == topic.id) {
            Some(group) => group.points.push(point),
            None => out.main.push(Group {
                topic,
                points: vec![point],
                more: 0,
            }),
        }
    }
    for group in &mut out.main {
        group.points.sort_by(|a, b| b.at.cmp(&a.at));
        let unseen = |p: &&Point| age(recent, p).is_none();
        group.more = group.topic.points.iter().filter(unseen).count() - group.points.len();
    }
    out.secondary = secondary(rest, &out.main);
    out.unnamed = out.secondary.len().saturating_sub(limits.extracts);
    out.secondary.truncate(limits.extracts);
    out
}

/// Los temas de `rest` que no están en `main`, cada uno con su mejor punto: primero hasta
/// [`OTHER_PROJECTS`] de otros proyectos y después el orden de `rest`.
fn secondary<'a>(rest: Vec<(&'a Topic, &'a Point)>, main: &[Group]) -> Vec<(&'a Topic, &'a Point)> {
    let mut named: HashSet<i64> = main.iter().map(|g| g.topic.id).collect();
    let (mut first, mut others) = (vec![], vec![]);
    for (topic, point) in rest {
        if !named.insert(topic.id) {
            continue;
        }
        if topic.project.is_some() && first.len() < OTHER_PROJECTS {
            first.push((topic, point));
        } else {
            others.push((topic, point));
        }
    }
    first.append(&mut others);
    first
}

/// Hace cuánto recibió el agente este punto completo, si fue dentro de la memoria corta.
fn age(recent: &Recent, point: &Point) -> Option<u64> {
    recent.age_of_key(Kind::Recalled, &key(point))
}

/// La clave de un punto en la memoria corta.
pub(super) fn key(point: &Point) -> String {
    point.id.to_string()
}

/// Los temas de todos los proyectos, todavía sin puntos; los de `current` sin raíz.
fn rows(c: &Connection, current: &str) -> rusqlite::Result<Vec<Topic>> {
    let mut stmt = c.prepare(
        "SELECT t.id, t.title, t.tags, p.root FROM topics t JOIN projects p ON t.project = p.id",
    )?;
    stmt.query_map([], |r| {
        let root: String = r.get(3)?;
        Ok(Topic {
            id: r.get(0)?,
            title: r.get(1)?,
            tags: tags_from(&r.get::<_, String>(2)?),
            project: (root != current).then_some(root),
            points: Vec::new(),
            exact: false,
        })
    })?
    .collect()
}

/// Los puntos de un tema dentro del período, del más nuevo al más viejo. Las fechas empiezan con
/// `AAAA-MM-DD` en UTC, así que el período se compara como texto contra días enteros: desde el
/// inicio de `since` hasta antes del día siguiente a `until`. Un punto entra si alguna de sus
/// fechas cae en el período; con período, lo que no tiene fecha queda afuera.
fn points(
    c: &Connection,
    topic: i64,
    query: &Query,
    combined: &Combined,
) -> rusqlite::Result<Vec<Point>> {
    let from = query.since.map(calendar::date);
    let before = query.until.map(|d| calendar::date(d + 1));
    let inside = |at: &str| {
        from.as_deref().is_none_or(|from| at >= from)
            && before
                .as_deref()
                .is_none_or(|before| !at.is_empty() && at < before)
    };
    let mut stmt = c.prepare_cached(
        "SELECT l.id, l.text, l.vector, n.at, l.unverified, n.unverified
         FROM lines l JOIN notes n ON l.note = n.id
         WHERE l.topic = ?1 ORDER BY n.id DESC, l.id",
    )?;
    let mut rows = stmt.query([topic])?;
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        let id = r.get(0)?;
        let mut dates = vec![r.get(3)?];
        let others = combined.get(&id).into_iter().flatten();
        dates.extend(others.map(|o| o.at.clone()));
        dates.sort_unstable_by(|a, b| b.cmp(a));
        dates.dedup();
        let Some(at) = dates.iter().find(|at| inside(at)).cloned() else {
            continue;
        };
        let text: String = r.get(1)?;
        out.push(Point {
            id,
            unverified: is_unverified(r.get(4)?, &text, &tags_from(&r.get::<_, String>(5)?)),
            text,
            // sin consulta no hay con qué compararlo
            vector: match query.text {
                Some(_) => from_blob(r.get(2)?),
                None => None,
            },
            at,
            dates,
            rank: None,
        });
    }
    // estable: a igual fecha, la nota guardada después va primero
    out.sort_by(|a, b| b.at.cmp(&a.at));
    Ok(out)
}
