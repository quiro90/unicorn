//! Líneas repetidas que ya están guardadas: qué se propone combinar y cómo se combina lo que la
//! persona eligió. La regla ([`group`]) es pura y la misma al analizar y al aplicar; solo mira el
//! texto y el bloque del que salió cada línea, nunca parecidos ni vectores.
use std::collections::{BTreeMap, HashMap, HashSet};

use anyhow::{Result, ensure};
use rusqlite::{Connection, params};
use serde::Serialize;

use super::lines::{Origin, combined_origins, is_unverified};
use super::store::tags_from;
use super::topics;

/// Por qué se propone un grupo.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// El modelo repitió la línea al leer un mismo bloque.
    Verified,
    /// Mismo texto en momentos o conversaciones distintas: puede haber ocurrido dos veces.
    Possible,
}

/// Una línea guardada, con lo que decide si está repetida.
#[derive(Debug, Clone)]
struct Line {
    id: i64,
    note: i64,
    topic: i64,
    block: Option<i64>,
    text: String,
    origins: Vec<Origin>,
    unverified: bool,
}

impl Line {
    /// Su fecha conocida más vieja.
    fn first_seen(&self) -> Option<&str> {
        let dates = self.origins.iter().map(|o| o.at.as_str());
        dates.filter(|at| !at.is_empty()).min()
    }

    /// Orden para elegir cuál queda: la más vieja con fecha y, a igual fecha, la de menor id.
    fn seniority(&self) -> (bool, Option<&str>, i64) {
        let first = self.first_seen();
        (first.is_none(), first, self.id)
    }
}

/// Líneas que se proponen combinar; la primera es la que queda.
struct Group<'a> {
    kind: Kind,
    lines: Vec<&'a Line>,
}

impl Group<'_> {
    /// Identifica el grupo por sus líneas y su contenido: si algo cambia, es otro grupo.
    fn fingerprint(&self) -> String {
        let mut members: Vec<_> = self
            .lines
            .iter()
            .map(|l| {
                let mut origins = l.origins.clone();
                origins.sort();
                (l.id, l.text.as_str(), origins)
            })
            .collect();
        members.sort();
        let text = format!("{:?}{members:?}", self.kind);
        format!("{:016x}", xxhash_rust::xxh3::xxh3_64(text.as_bytes()))
    }
}

/// Agrupa las líneas de un mismo tema con igual texto. Primero las de un mismo bloque; la que
/// queda de cada uno de esos grupos se compara con el resto.
fn group(lines: &[Line]) -> Vec<Group<'_>> {
    let mut same_text: BTreeMap<(i64, String), Vec<&Line>> = BTreeMap::new();
    for line in lines {
        same_text
            .entry((line.topic, normalized(&line.text)))
            .or_default()
            .push(line);
    }
    let mut out = Vec::new();
    for mut lines in same_text.into_values().filter(|lines| lines.len() > 1) {
        lines.sort_by(|a, b| a.seniority().cmp(&b.seniority()));
        let mut blocks: Vec<Vec<&Line>> = Vec::new();
        for line in lines {
            match blocks
                .iter_mut()
                .find(|b| line.block.is_some() && b[0].block == line.block)
            {
                Some(block) => block.push(line),
                None => blocks.push(vec![line]),
            }
        }
        let kept: Vec<&Line> = blocks.iter().map(|block| block[0]).collect();
        let verified = blocks.into_iter().map(|lines| (Kind::Verified, lines));
        out.extend(
            verified
                .chain([(Kind::Possible, kept)])
                .filter(|(_, lines)| lines.len() > 1)
                .map(|(kind, lines)| Group { kind, lines }),
        );
    }
    out
}

/// El texto sin diferencias de espacios, mayúsculas ni puntuación final. El signo de pregunta
/// queda: cambia lo que se dice.
fn normalized(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    words
        .join(" ")
        .to_lowercase()
        .trim_end_matches(['.', ',', ';', ':', '!', '…', ' '])
        .to_owned()
}

/// Lo que encontró un análisis.
#[derive(Debug, Default, Serialize)]
pub struct Analysis {
    pub notes: i64,
    /// Líneas que desaparecerían al combinar todo.
    pub redundant: usize,
    pub groups: Vec<GroupView>,
}

#[derive(Debug, Serialize)]
pub struct GroupView {
    /// Con qué se lo elige al combinar.
    pub fingerprint: String,
    pub kind: Kind,
    pub project: String,
    pub topic: String,
    /// La primera es la que queda, con las fechas y orígenes de todas.
    pub lines: Vec<GroupLine>,
}

#[derive(Debug, Serialize)]
pub struct GroupLine {
    pub id: i64,
    pub text: String,
    pub origins: Vec<Origin>,
}

/// Busca líneas repetidas en los proyectos incluidos, sin escribir nada.
pub fn analyze(conn: &Connection) -> Result<Analysis> {
    // todas las consultas ven la misma base aunque una corrida esté guardando
    let c = conn.unchecked_transaction()?;
    let names = topic_names(&c)?;
    let lines = load(&c)?;
    let groups: Vec<GroupView> = group(&lines)
        .iter()
        .map(|g| {
            let (project, topic) = names.get(&g.lines[0].topic).cloned().unwrap_or_default();
            GroupView {
                fingerprint: g.fingerprint(),
                kind: g.kind,
                project,
                topic,
                lines: g
                    .lines
                    .iter()
                    .map(|l| GroupLine {
                        id: l.id,
                        text: l.text.clone(),
                        origins: l.origins.clone(),
                    })
                    .collect(),
            }
        })
        .collect();
    Ok(Analysis {
        notes: c.query_row(
            "SELECT COUNT(*) FROM notes n JOIN topics t ON n.topic = t.id
             JOIN projects p ON t.project = p.id WHERE p.excluded = 0",
            [],
            |r| r.get(0),
        )?,
        redundant: groups.iter().map(|g| g.lines.len() - 1).sum(),
        groups,
    })
}

/// Combina los grupos elegidos por su huella y devuelve cuántas líneas se quitaron. Va en una
/// transacción: vuelve a agrupar y, si alguno ya no existe igual, falla sin cambiar nada.
pub fn combine(c: &Connection, chosen: &[String]) -> Result<usize> {
    ensure!(!chosen.is_empty(), "choose at least one group");
    let lines = load(c)?;
    let groups: HashMap<String, Group> = group(&lines)
        .into_iter()
        .map(|g| (g.fingerprint(), g))
        .collect();
    let chosen: HashSet<&String> = chosen.iter().collect();
    let mut chosen: Vec<&Group> = chosen
        .into_iter()
        .map(|fingerprint| groups.get(fingerprint))
        .collect::<Option<_>>()
        .ok_or_else(|| anyhow::anyhow!("the memory changed since the analysis; analyze again"))?;
    // primero los de un mismo bloque: lo que queda de ellos puede estar en un grupo posible
    chosen.sort_by_key(|g| g.kind == Kind::Possible);
    let mut removed = 0;
    for group in &chosen {
        let (kept, copies) = group.lines.split_first().expect("un grupo tiene líneas");
        for copy in copies {
            absorb(c, kept, copy)?;
        }
        removed += copies.len();
    }
    for topic in chosen
        .iter()
        .map(|g| g.lines[0].topic)
        .collect::<HashSet<_>>()
    {
        topics::refresh_vector(c, topic)?;
    }
    Ok(removed)
}

/// Pasa las apariciones de `copy` a `kept` y la borra, con su nota si queda vacía.
fn absorb(c: &Connection, kept: &Line, copy: &Line) -> Result<()> {
    c.execute(
        "INSERT INTO line_origins(line, at, agent, session)
         SELECT ?1, n.at, n.agent, n.session FROM notes n WHERE n.id = ?2",
        [kept.id, copy.note],
    )?;
    c.execute(
        "UPDATE line_origins SET line = ?1 WHERE line = ?2",
        [kept.id, copy.id],
    )?;
    // la marca guardada de la copia también cuenta: pudo recibirla de otra en esta misma combinación
    c.execute(
        "UPDATE lines SET unverified = unverified OR ?2
            OR (SELECT unverified FROM lines WHERE id = ?3) WHERE id = ?1",
        params![kept.id, copy.unverified, copy.id],
    )?;
    c.execute("DELETE FROM lines WHERE id = ?1", [copy.id])?;
    c.execute(
        "DELETE FROM notes WHERE id = ?1 AND NOT EXISTS (SELECT 1 FROM lines WHERE note = ?1)",
        [copy.note],
    )?;
    Ok(())
}

/// Las líneas de los proyectos incluidos.
fn load(c: &Connection) -> Result<Vec<Line>> {
    let mut combined = combined_origins(c, None)?;
    let mut stmt = c.prepare(
        "SELECT l.id, l.note, l.topic, n.block, l.text, n.at, n.agent, n.session, l.unverified,
            n.unverified
         FROM lines l JOIN notes n ON l.note = n.id JOIN topics t ON l.topic = t.id
         JOIN projects p ON t.project = p.id WHERE p.excluded = 0 ORDER BY l.id",
    )?;
    let rows = stmt.query_map([], |r| {
        let id = r.get(0)?;
        let text: String = r.get(4)?;
        let mut origins = vec![Origin {
            at: r.get(5)?,
            agent: r.get(6)?,
            session: r.get(7)?,
        }];
        origins.extend(combined.remove(&id).unwrap_or_default());
        Ok(Line {
            id,
            note: r.get(1)?,
            topic: r.get(2)?,
            block: r.get(3)?,
            unverified: is_unverified(r.get(8)?, &text, &tags_from(&r.get::<_, String>(9)?)),
            text,
            origins,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Proyecto y título de cada tema.
fn topic_names(c: &Connection) -> Result<HashMap<i64, (String, String)>> {
    let mut stmt = c.prepare(
        "SELECT t.id, p.root, t.title FROM topics t JOIN projects p ON t.project = p.id",
    )?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

#[cfg(test)]
mod tests {
    use super::super::store::{self, Store};
    use super::super::topics::tests::{new, store as base};
    use super::super::topics::{JOIN, save, view};
    use super::*;

    /// Guarda una nota del tema común, de un bloque y una fecha; devuelve su tema.
    fn note(s: &mut Store, p: i64, block: i64, at: &str, lines: &[&str]) -> i64 {
        let mut note = new("Caché", lines, &["cache"], Some([1.0, 0.0]), "s1");
        note.at = at.into();
        note.block = Some(block);
        s.write(|c| {
            c.execute(
                "INSERT INTO messages(id, project, agent, origin_session, role, hash, session_occurrence)
                 VALUES(?1, ?2, 'claude', 's1', 'user', 0, 1) ON CONFLICT DO NOTHING",
                [block, p],
            )?;
            save(c, p, note, JOIN)
        })
        .unwrap()
        .topic
    }

    fn of_kind(a: &Analysis, kind: Kind) -> Vec<&GroupView> {
        a.groups.iter().filter(|g| g.kind == kind).collect()
    }

    fn count(s: &Store, table: &str) -> i64 {
        let sql = format!("SELECT COUNT(*) FROM {table}");
        s.conn().query_row(&sql, [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn combining_the_verified_group_leaves_the_rest_untouched() {
        let (_tmp, mut s, p) = base("sess-dup-kinds");
        let topic = note(
            &mut s,
            p,
            1,
            "2026-12-02",
            &[
                "Se eligió SQLite.",
                "se eligió  sqlite",
                "Se eligió SQLite",
                "Idea única.",
            ],
        );
        note(&mut s, p, 2, "2026-12-03", &["Se activó WAL."]);
        note(&mut s, p, 3, "2026-12-05", &["Se activó WAL."]);
        let found = analyze(s.conn()).unwrap();
        assert_eq!(
            (found.notes, found.redundant, found.groups.len()),
            (3, 3, 2)
        );
        let verified = of_kind(&found, Kind::Verified)[0].fingerprint.clone();
        let repeated = [verified.clone(), verified.clone()];
        assert_eq!(s.write(|c| combine(c, &repeated)).unwrap(), 2);

        let after = analyze(s.conn()).unwrap();
        assert_eq!(after.groups.len(), 1);
        assert_eq!(after.groups[0].kind, Kind::Possible);
        let v = view(s.conn(), topic).unwrap().unwrap();
        let first = v.notes.iter().find(|n| n.at == "2026-12-02").unwrap();
        assert_eq!(first.lines[0].text, "Se eligió SQLite.");
        assert_eq!(first.lines[0].also.len(), 2, "tres apariciones en total");
        assert_eq!(first.lines[1].text, "Idea única.");
        // doble envío: la huella ya no existe y no cambia nada
        assert!(s.write(|c| combine(c, &[verified])).is_err());
        assert_eq!(count(&s, "lines"), 4);
    }

    #[test]
    fn a_possible_group_keeps_every_date_and_the_reversal_apart() {
        let (_tmp, mut s, p) = base("sess-dup-possible");
        let topic = note(&mut s, p, 9, "2026-12-09", &["Se implementó la caché"]);
        note(&mut s, p, 4, "2026-12-04", &["Se descartó"]);
        note(&mut s, p, 2, "2026-12-02", &["Se implementó la caché."]);
        let before = (count(&s, "events"), count(&s, "sources"));
        let found = analyze(s.conn()).unwrap();
        assert_eq!(found.groups.len(), 1);
        let group = &found.groups[0];
        assert_eq!(group.kind, Kind::Possible);
        assert_eq!(group.lines[0].origins[0].at, "2026-12-02");
        let chosen = [group.fingerprint.clone()];
        s.write(|c| combine(c, &chosen)).unwrap();
        let v = view(s.conn(), topic).unwrap().unwrap();
        // la nota del 9 quedó vacía y se fue; su fecha no
        assert_eq!(v.notes.len(), 2);
        assert_eq!(v.notes[0].lines[0].text, "Se descartó");
        assert_eq!(v.notes[1].lines[0].also[0].at, "2026-12-09");
        assert_eq!(before, (count(&s, "events"), count(&s, "sources")));
    }

    #[test]
    fn both_kinds_of_one_text_combine_together() {
        let (_tmp, mut s, p) = base("sess-dup-both");
        note(
            &mut s,
            p,
            1,
            "2026-12-02",
            &["Se activó WAL.", "Se activó WAL"],
        );
        note(
            &mut s,
            p,
            2,
            "2026-12-01",
            &["Se activó WAL.", "Se activó WAL"],
        );
        let found = analyze(s.conn()).unwrap();
        assert_eq!(of_kind(&found, Kind::Verified).len(), 2);
        assert_eq!(of_kind(&found, Kind::Possible).len(), 1);
        let mut all: Vec<String> = found.groups.iter().map(|g| g.fingerprint.clone()).collect();
        all.reverse();
        assert_eq!(s.write(|c| combine(c, &all)).unwrap(), found.redundant);
        let after = analyze(s.conn()).unwrap();
        assert!(after.groups.is_empty());
        assert_eq!((count(&s, "lines"), count(&s, "line_origins")), (1, 3));
        assert_eq!(after.notes, 1);
    }

    #[test]
    fn only_the_exact_text_groups_and_the_order_does_not_matter() {
        assert_eq!(normalized(" Se usa  WAL. "), normalized("se usa wal"));
        for (a, b) in [
            ("Tope de 300 MB.", "Tope de 500 MB."),
            ("Se usa WAL.", "No se usa WAL."),
            ("Falla en Linux.", "Falla en macOS."),
            ("Se usa WAL.", "¿Se usa WAL?"),
            ("Se usa WAL.", "Se usa WAL?"),
        ] {
            assert_ne!(normalized(a), normalized(b));
        }
        let line = |id: i64, at: &str| Line {
            id,
            note: id,
            topic: 1,
            block: Some(id),
            text: "Se activó WAL.".into(),
            origins: vec![Origin {
                at: at.into(),
                agent: "claude".into(),
                session: "s".into(),
            }],
            unverified: false,
        };
        let mut lines = vec![line(1, ""), line(2, "2026-12-03"), line(3, "2026-12-02")];
        let first = group(&lines)[0].fingerprint();
        assert_eq!(group(&lines)[0].lines[0].id, 3);
        lines.reverse();
        assert_eq!(group(&lines)[0].fingerprint(), first);
        lines[0].topic = 2;
        assert_ne!(group(&lines)[0].fingerprint(), first);
    }

    #[test]
    fn a_stale_empty_or_invented_choice_changes_nothing() {
        let (_tmp, mut s, p) = base("sess-dup-stale");
        note(
            &mut s,
            p,
            1,
            "2026-12-02",
            &["Se activó WAL.", "Se activó WAL"],
        );
        note(
            &mut s,
            p,
            2,
            "2026-12-03",
            &["Se eligió Blink.", "Se eligió Blink"],
        );
        let found = analyze(s.conn()).unwrap();
        let all: Vec<String> = found.groups.iter().map(|g| g.fingerprint.clone()).collect();
        assert!(s.write(|c| combine(c, &[])).is_err());
        assert!(
            s.write(|c| combine(c, &[all[0].clone(), "inventada".into()]))
                .is_err()
        );
        // una edición entre el análisis y la combinación: tampoco se aplica el grupo intacto
        s.write(|c| {
            Ok(c.execute(
                "UPDATE lines SET text = 'Otra cosa.' WHERE text = 'Se eligió Blink'",
                [],
            )?)
        })
        .unwrap();
        assert!(s.write(|c| combine(c, &all)).is_err());
        assert_eq!(count(&s, "lines"), 4);
        // un fallo a mitad de camino deshace lo hecho
        let trigger = "CREATE TRIGGER roto BEFORE DELETE ON lines
                       BEGIN SELECT RAISE(ABORT, 'disco lleno'); END";
        s.write(|c| Ok(c.execute_batch(trigger)?)).unwrap();
        let fresh = analyze(s.conn()).unwrap().groups[0].fingerprint.clone();
        assert!(s.write(|c| combine(c, &[fresh])).is_err());
        assert_eq!((count(&s, "lines"), count(&s, "line_origins")), (4, 0));
    }

    #[test]
    fn the_unverified_mark_survives_combining_both_kinds_at_once() {
        let (_tmp, mut s, p) = base("sess-dup-unverified-chain");
        note(&mut s, p, 1, "2026-12-01", &["Se usa `WAL`."]);
        let topic = note(
            &mut s,
            p,
            2,
            "2026-12-02",
            &["Se usa `WAL`.", "Se usa `wal`"],
        );
        s.write(|c| {
            let sql = r#"UPDATE notes SET unverified = '["wal"]' WHERE at = '2026-12-02'"#;
            Ok(c.execute(sql, [])?)
        })
        .unwrap();
        let found = analyze(s.conn()).unwrap();
        let all: Vec<String> = found.groups.iter().map(|g| g.fingerprint.clone()).collect();
        assert_eq!(all.len(), 2);
        s.write(|c| combine(c, &all)).unwrap();
        let v = view(s.conn(), topic).unwrap().unwrap();
        assert_eq!((v.notes.len(), v.notes[0].lines.len()), (1, 1));
        assert!(v.notes[0].lines[0].unverified);
    }

    #[test]
    fn an_unverified_copy_marks_the_line_and_excluded_projects_are_not_analyzed() {
        let (_tmp, mut s, p) = base("sess-dup-unverified");
        note(&mut s, p, 1, "2026-12-02", &["Se usa `WAL`."]);
        let topic = note(&mut s, p, 2, "2026-12-03", &["Se usa `WAL`."]);
        s.write(|c| {
            let sql = r#"UPDATE notes SET unverified = '["WAL"]' WHERE at = '2026-12-03'"#;
            Ok(c.execute(sql, [])?)
        })
        .unwrap();
        let chosen = [analyze(s.conn()).unwrap().groups[0].fingerprint.clone()];
        s.write(|c| combine(c, &chosen)).unwrap();
        let v = view(s.conn(), topic).unwrap().unwrap();
        assert!(v.notes[0].lines[0].unverified);

        note(&mut s, p, 3, "2026-12-04", &["Se usa `WAL`."]);
        s.write(|c| Ok(c.execute("UPDATE projects SET excluded = 1 WHERE id = ?1", [p])?))
            .unwrap();
        let excluded = analyze(s.conn()).unwrap();
        assert_eq!((excluded.notes, excluded.groups.len()), (0, 0));
        assert!(store::projects(s.conn()).unwrap()[0].excluded);
    }
}
