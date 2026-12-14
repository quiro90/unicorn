use super::select::{OTHER_PROJECTS, POINTS_PER_TITLE};
use super::*;
use crate::memory::sessions::extract::Note;
use crate::memory::sessions::store;
use crate::memory::sessions::topics::{JOIN, NewNote, save};
use crate::test_util::TempPath;

/// [`super::recall`] de un agente nuevo: sin nada visto.
fn recall(dir: &Path, query: &Query, vector: QueryVector, now: u64) -> String {
    super::recall(dir, query, vector, Recent::load(dir, 120), now)
}

/// La misma consulta del agente `agent` a la hora `now`, con la memoria corta en `dir`.
fn recall_as(agent: &str, dir: &Path, query: &Query, now: u64) -> String {
    let recent = Recent::load_in(&dir.join("recent.json"), dir, agent, 120, now);
    super::recall(dir, query, &|_| None, recent, now)
}

/// Los puntos completos de una respuesta.
fn hints(out: &str) -> Vec<&str> {
    out.lines().filter(|l| l.starts_with("  hint (")).collect()
}

/// Una base con un tema por cada (título, líneas, tags, proyecto), sin vectores de línea.
fn base(name: &str, topics: &[(&str, Vec<String>, &[&str], &str)]) -> TempPath {
    let tmp = TempPath::new(name);
    let mut s = store::Store::open(&tmp.join(DB)).unwrap();
    s.write(|c| {
        for (title, lines, tags, root) in topics {
            let p = store::project_id(c, root, true)?.unwrap();
            let mut n = note(title, &[], [1.0, 0.0], "2026-12-05T10:00:00Z");
            n.note.lines = lines.clone();
            n.note.tags = tags.iter().map(|t| t.to_string()).collect();
            // umbral imposible: cada nota abre su tema
            save(c, p, n, 2.0)?;
        }
        Ok(())
    })
    .unwrap();
    tmp
}

fn numbered(text: &str, n: usize) -> Vec<String> {
    (0..n).map(|i| format!("{text} número{i}.")).collect()
}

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
    assert!(out.starts_with("topic: Base de datos · 2 points · 2026-12-04..2026-12-05\n"));
    assert!(out.contains("hint (2026-12-05 10:00): Se propuso `Redis`, se eligió `SQLite`."));
    assert!(out.contains("hint (2026-12-04 10:00): Se propuso `Redis`."));
    assert!(!out.contains("Interfaz"));
    assert!(!out.contains("(replaced)"));
    let lines = out.lines().filter(|l| l.contains("hint")).count();
    assert_eq!(lines, 2);
    let log = std::fs::read_to_string(tmp.join(EVENTS)).unwrap();
    assert_eq!(log.lines().count(), 1);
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
    let current = out.find("topic: Base de datos · 2 points · 2026-12-04..2026-12-05\n");
    let other = out.find("topic: Facturas · 1 point · 2026-12-06 · project: /otro\n");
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
    assert!(out.contains("  … 20 more\n"), "{out}");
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
    // el punto de «Versión» no la nombra ni se parece: el título solo no alcanza
    assert!(out.starts_with("topic: Pruebas"), "{out}");
    assert!(!out.contains("topic: Versión"), "{out}");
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
        out.starts_with("topic: Caché · 3 points · unknown date\n"),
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

#[test]
fn the_best_points_are_chosen_among_all_topics_and_shown_whole() {
    let long = format!("La caché {} queda decidida.", "x ".repeat(600));
    let tmp = base(
        "sess-recall-points",
        &[
            ("Motor", numbered("La caché del motor", 20), &[], "/r"),
            ("Red", vec![long.clone(), "Otra cosa.".into()], &[], "/r"),
        ],
    );
    let none = |_: &str| None;
    let mut q = ask("caché");
    let out = recall(&tmp, &q, &none, 1);
    // un tema puede aportar más de cinco, y el total tiene un tope
    assert_eq!(hints(&out).len(), POINTS, "{out}");
    assert!(
        out.contains("topic: Motor · 20 points · 2026-12-05\n"),
        "{out}"
    );
    // «La caché» es todo lo que se pidió: cuentan igual, y el largo no corta nada
    q.limits.points = 30;
    let all = recall(&tmp, &q, &none, 1);
    assert_eq!(hints(&all).len(), 21, "{all}");
    assert!(all.contains(&long), "{all}");
    assert!(!all.contains("Otra cosa."), "{all}");
    assert!(!all.contains("more matches"), "{all}");
    // si responde uno solo, sale uno solo
    assert_eq!(
        hints(&recall(&tmp, &ask("queda decidida"), &none, 1)).len(),
        1
    );
}

#[test]
fn a_long_topic_named_in_the_query_does_not_cover_the_answers_of_others() {
    let tmp = base(
        "sess-recall-title-flood",
        &[
            (
                "instalador",
                numbered("Se conservan las claves", 30),
                &["descarga"],
                "/r",
            ),
            (
                "modelos",
                vec!["La descarga se reintenta.".into()],
                &[],
                "/r",
            ),
        ],
    );
    let out = recall(&tmp, &ask("instalador descarga"), &|_| None, 1);
    assert!(out.starts_with("topic: modelos"), "{out}");
}

#[test]
fn the_exact_title_goes_first_with_its_newest_points() {
    let tmp = base(
        "sess-recall-exact",
        &[
            (
                "Cambios del instalador",
                numbered("El instalador cambia", 5),
                &[],
                "/r",
            ),
            (
                "Instalador",
                numbered("Se conservan las claves", 40),
                &[],
                "/r",
            ),
        ],
    );
    let none = |_: &str| None;
    let out = recall(&tmp, &ask("instalador"), &none, 1);
    assert!(out.starts_with("topic: Instalador · 40 points"), "{out}");
    assert_eq!(hints(&out).len(), POINTS_PER_TITLE, "{out}");
    assert!(out.contains("  … 15 more\n"), "{out}");
    assert!(
        out.contains("\n  Cambios del instalador · 5 points"),
        "{out}"
    );
    // un tema corto deja lugar a lo demás que responde
    let out = recall(&tmp, &ask("cambios del instalador"), &none, 1);
    assert!(out.starts_with("topic: Cambios del instalador"), "{out}");
}

#[test]
fn other_topics_are_named_once_with_the_words_that_matched() {
    let far = format!("{} la caché quedó afuera del motor.", "palabra ".repeat(30));
    let mut topics = vec![("Motor", numbered("La caché", 3), &[][..], "/r")];
    let titles: Vec<String> = (0..12).map(|i| format!("Tema{i}")).collect();
    topics.extend(
        titles
            .iter()
            .map(|t| (t.as_str(), vec![far.clone()], &[][..], "/r")),
    );
    let tmp = base("sess-recall-secondary", &topics);
    let mut q = ask("caché");
    q.limits.points = 2;
    let out = recall(&tmp, &q, &|_| None, 1);
    let (main, more) = out.split_once("-- more matches").unwrap();
    assert_eq!(hints(main).len(), 2, "{out}");
    assert!(main.contains("  … 1 more\n"), "{out}");
    assert!(!more.contains("Motor ·"), "{out}");
    assert_eq!(more.matches(" · 1 point · ").count(), EXTRACTS, "{out}");
    assert_eq!(more.matches("la caché quedó").count(), EXTRACTS, "{out}");
    assert!(more.contains("  … 4 more topics\n"), "{out}");
    q.limits.extracts = 0;
    assert!(!recall(&tmp, &q, &|_| None, 1).contains(" · \""));
    // solo los temas con puntos completos suman interés
    let log = std::fs::read_to_string(tmp.join(EVENTS)).unwrap();
    assert_eq!(log.lines().count(), 2);
}

#[test]
fn related_tags_are_new_words_and_appear_once() {
    let long = "una frase larga que no sirve";
    let tmp = base(
        "sess-recall-tags",
        &[
            (
                "Motor",
                vec!["La caché se mide.".into()],
                &["caché", "motor", "SQLite", long],
                "/r",
            ),
            (
                "Red",
                vec!["La caché se vacía.".into()],
                &["http", "sqlite"],
                "/r",
            ),
            // el tag de otro proyecto no orienta en este
            (
                "Ajeno",
                vec!["La caché se borra.".into()],
                &["facturas"],
                "/otro",
            ),
        ],
    );
    let out = recall(&tmp, &ask("caché"), &|_| None, 1);
    let line = out.lines().last().unwrap().to_lowercase();
    assert_eq!(line, "-- related tags: sqlite, http", "{out}");
    let plain = fixture("sess-recall-no-tags");
    assert!(!recall(&plain, &ask("tema oscuro"), &|_| None, 1).contains("related tags"));
}

#[test]
fn the_current_project_goes_first_even_with_a_weaker_answer() {
    let tmp = base(
        "sess-recall-project-first",
        &[
            (
                "Ajeno",
                vec!["La caché del motor se vacía.".into()],
                &[],
                "/otro",
            ),
            ("Propio", vec!["La caché se mide.".into()], &[], "/r"),
        ],
    );
    let out = recall(&tmp, &ask("caché motor"), &|_| None, 1);
    let (own, other) = (out.find("topic: Propio"), out.find("topic: Ajeno"));
    assert!(matches!((own, other), (Some(a), Some(b)) if a < b), "{out}");
}

#[test]
fn a_period_without_a_query_shows_its_newest_points() {
    let tmp = fixture("sess-recall-newest");
    let mut q = between(None, Some("2026-12-01"), None);
    q.limits.points = 1;
    let out = recall(&tmp, &q, &|_| None, 1);
    assert!(out.starts_with("topic: Interfaz"), "{out}");
    assert_eq!(hints(&out).len(), 1, "{out}");
    assert!(
        out.contains("\n  Base de datos · 2 points · 2026-12-04..2026-12-05 · \""),
        "{out}"
    );
}

#[test]
fn asking_again_brings_the_points_not_seen_yet() {
    let tmp = base(
        "sess-recall-again",
        &[("Motor", numbered("La caché del motor", 20), &[], "/r")],
    );
    let q = ask("caché");
    let first = recall_as("a", &tmp, &q, 100);
    let second = recall_as("a", &tmp, &q, 140);
    assert_eq!(
        (hints(&first).len(), hints(&second).len()),
        (16, 4),
        "{second}"
    );
    assert!(
        second.starts_with("-- 16 points already shown 40 s ago, omitted\n"),
        "{second}"
    );
    assert!(
        hints(&second).iter().all(|h| !first.contains(h)),
        "{second}"
    );
    // lo que falta ya lo tiene: no queda nada por anunciar
    assert!(
        first.contains("  … 4 more\n") && !second.contains(" more\n"),
        "{second}"
    );
    // otras palabras, los mismos puntos
    let third = recall_as("a", &tmp, &ask("caché motor"), 150);
    assert_eq!(
        third,
        "-- no other points than those shown 10 s ago; change the words or the period\n"
    );
    // otro agente, o pasada la ventana: desde el principio
    assert_eq!(recall_as("b", &tmp, &q, 150), first);
    assert_eq!(recall_as("a", &tmp, &q, 400), first);
}

#[test]
fn an_extract_does_not_count_as_seen() {
    let tmp = base(
        "sess-recall-extract-seen",
        &[
            ("Motor", vec!["La caché se mide.".into()], &[], "/r"),
            ("Red", vec!["La caché se vacía.".into()], &[], "/r"),
        ],
    );
    let mut q = ask("caché");
    q.limits.points = 1;
    let first = recall_as("a", &tmp, &q, 1);
    let named = if first.starts_with("topic: Motor") {
        "Red"
    } else {
        "Motor"
    };
    assert!(first.contains(&format!("\n  {named} · 1 point")), "{first}");
    q.text = Some(named);
    let opened = recall_as("a", &tmp, &q, 2);
    assert!(opened.starts_with(&format!("topic: {named}")), "{opened}");
    assert_eq!(hints(&opened).len(), 1, "{opened}");
}

#[test]
fn repeating_a_title_continues_with_the_older_points() {
    let tmp = base(
        "sess-recall-title-pages",
        &[("Motor", numbered("Detalle", 40), &[], "/r")],
    );
    let first = recall_as("a", &tmp, &ask("motor"), 1);
    let second = recall_as("a", &tmp, &ask("motor"), 2);
    assert_eq!((hints(&first).len(), hints(&second).len()), (25, 15));
}

#[test]
fn other_projects_go_first_among_the_secondary_topics() {
    let line = || vec!["La caché se mide.".to_owned()];
    let own: Vec<String> = (0..12).map(|i| format!("Propio{i}")).collect();
    let other: Vec<String> = (0..5).map(|i| format!("Ajeno{i}")).collect();
    let mut topics = vec![("Motor", numbered("La caché", 3), &[][..], "/r")];
    topics.extend(own.iter().map(|t| (t.as_str(), line(), &[][..], "/r")));
    topics.extend(other.iter().map(|t| (t.as_str(), line(), &[][..], "/otro")));
    let tmp = base("sess-recall-others-first", &topics);
    let mut q = ask("caché");
    q.limits.points = 3;
    let out = recall(&tmp, &q, &|_| None, 1);
    // los puntos completos siguen siendo del proyecto actual
    let (main, more) = out.split_once("-- more matches").unwrap();
    assert!(!main.contains("/otro"), "{out}");
    let named: Vec<bool> = more
        .lines()
        .filter(|l| l.contains(" · 1 point · "))
        .map(|l| l.contains("project: /otro"))
        .collect();
    assert_eq!(named.len(), EXTRACTS, "{out}");
    assert!(named[..OTHER_PROJECTS].iter().all(|other| *other), "{out}");
    assert!(named[OTHER_PROJECTS..].iter().all(|other| !other), "{out}");
    // sin nada relacionado en otros proyectos, la lista es toda del actual
    q.project = "/otro";
    q.limits.points = 5;
    let out = recall(&tmp, &q, &|_| None, 1);
    assert_eq!(out.matches("project: /r").count(), EXTRACTS, "{out}");
}
