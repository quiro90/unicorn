//! La identidad de mensajes en una corrida completa: cada caso cuenta lo que llega al modelo.
use std::sync::{Arc, Mutex};

use super::*;

/// Carpetas temporales de una corrida y un modelo falso que anota lo que recibe.
pub(super) struct Fixture {
    pub(super) tmp: TempPath,
    asked: Arc<Mutex<Vec<String>>>,
    base: String,
}

impl Fixture {
    pub(super) fn new(name: &str, reply: &str) -> Self {
        let tmp = TempPath::new(name);
        std::fs::create_dir_all(tmp.join("repo")).unwrap();
        let (base, asked) = fake_server(vec![completion(reply); 10]);
        Fixture { tmp, asked, base }
    }

    pub(super) fn cwd(&self) -> String {
        self.tmp.join("repo").to_string_lossy().to_string()
    }

    pub(super) fn memory(&self) -> PathBuf {
        self.tmp.join("memory")
    }

    /// Escribe un historial debajo de la carpeta personal.
    pub(super) fn write(&self, path: &str, lines: &[serde_json::Value]) {
        let path = self.tmp.join("home").join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
        std::fs::write(path, text).unwrap();
    }

    fn claude(&self, session: &str, lines: &[serde_json::Value]) {
        self.write(&format!(".claude/projects/repo/{session}.jsonl"), lines);
    }

    fn try_run(&self) -> Result<Summary> {
        let base = self.base.clone();
        let start = move |_: &Sessions, _: &Path| {
            Ok(Backend {
                base: base.clone(),
                server: None,
            })
        };
        let home = self.tmp.join("home");
        run(&self.memory(), &config(&self.tmp), &deps(&home, &start))
    }

    /// Lo que llegó al modelo en esta corrida.
    pub(super) fn run(&self) -> String {
        self.asked.lock().unwrap().clear();
        self.try_run().unwrap();
        self.asked.lock().unwrap().join("\n")
    }

    /// Los pedidos de la última corrida, uno por bloque.
    pub(super) fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }

    pub(super) fn count(&self, sql: &str) -> i64 {
        let store = Store::open(&self.memory().join(DB)).unwrap();
        store.conn().query_row(sql, [], |r| r.get(0)).unwrap()
    }

    /// Un mensaje del usuario con el formato de Claude Code.
    fn user(&self, session: &str, id: &str, text: &str) -> serde_json::Value {
        json!({"type":"user","uuid":id,"sessionId":session,"cwd":self.cwd(),
            "timestamp":"2026-12-05T10:00:00Z","message":{"content":text}})
    }

    /// La copia que deja una bifurcación: otra sesión y otro `uuid`, con `forkedFrom`.
    fn forked(&self, session: &str, parent: &str, id: &str, text: &str) -> serde_json::Value {
        let mut line = self.user(session, &format!("{session}-{id}"), text);
        line["forkedFrom"] = json!({"sessionId": parent, "messageUuid": id});
        line
    }
}

pub(super) fn times(asked: &str, text: &str) -> usize {
    asked.matches(text).count()
}

const COMMON: [(&str, &str); 3] = [
    ("u1", "comun primero"),
    ("u2", "comun segundo"),
    ("u3", "comun tercero"),
];

impl Fixture {
    fn parent(&self) {
        let mut lines: Vec<_> = COMMON
            .iter()
            .map(|(id, text)| self.user("padre", id, text))
            .collect();
        lines.push(self.user("padre", "u4", "sigue el padre"));
        self.claude("padre", &lines);
    }

    fn fork(&self) {
        let mut lines: Vec<_> = COMMON
            .iter()
            .map(|(id, text)| self.forked("rama", "padre", id, text))
            .collect();
        lines.push(self.user("rama", "r4", "sigue la rama"));
        self.claude("rama", &lines);
    }

    fn assert_common_once(&self, asked: &str) {
        for text in [
            "comun primero",
            "comun tercero",
            "sigue el padre",
            "sigue la rama",
        ] {
            assert_eq!(times(asked, text), 1, "{text}: {asked}");
        }
        assert_eq!(self.count("SELECT COUNT(*) FROM messages"), 5);
        assert_eq!(self.count("SELECT COUNT(*) FROM appearances"), 8);
    }
}

#[test]
fn a_fork_in_the_same_run_is_extracted_once_and_keeps_both_origins() {
    let f = Fixture::new("sess-copies-same-run", "nothing");
    f.parent();
    f.fork();
    f.assert_common_once(&f.run());
}

#[test]
fn a_fork_in_another_run_is_extracted_once_in_both_orders() {
    for (name, first, second) in [
        (
            "sess-copies-a",
            Fixture::parent as fn(&Fixture),
            Fixture::fork as fn(&Fixture),
        ),
        ("sess-copies-b", Fixture::fork, Fixture::parent),
    ] {
        let f = Fixture::new(name, "nothing");
        first(&f);
        let before = f.run();
        second(&f);
        f.assert_common_once(&format!("{before}\n{}", f.run()));
    }
}

#[test]
fn a_source_with_only_copies_records_them_without_asking_the_model() {
    let f = Fixture::new("sess-copies-only", "# Base\n- Se eligió SQLite.");
    f.claude("padre", &[f.user("padre", "u1", "usemos SQLite")]);
    f.run();
    let (notes, clock) = ("SELECT COUNT(*) FROM notes", "SELECT clock FROM projects");
    assert_eq!((f.count(notes), f.count(clock)), (1, 1));
    f.claude("rama", &[f.forked("rama", "padre", "u1", "usemos SQLite")]);
    assert_eq!(f.run(), "");
    assert_eq!((f.count(notes), f.count(clock)), (1, 1));
    assert_eq!(f.count("SELECT COUNT(*) FROM events"), 1);
    assert_eq!(f.count("SELECT COUNT(*) FROM appearances"), 2);
}

#[test]
fn equal_text_without_evidence_is_kept_and_a_changed_message_is_read_again() {
    let f = Fixture::new("sess-copies-kept", "nothing");
    // dos IDs distintos en una sesión, y otro perfil sin vínculo
    f.claude(
        "s1",
        &[f.user("s1", "u1", "dale"), f.user("s1", "u2", "dale")],
    );
    f.write(
        ".claude-otro/projects/repo/s2.jsonl",
        &[f.user("s2", "u1", "dale")],
    );
    assert_eq!(times(&f.run(), "dale"), 3);
    f.claude(
        "s1",
        &[
            f.user("s1", "u1", "dale, con WAL"),
            f.user("s1", "u2", "dale"),
        ],
    );
    let asked = f.run();
    assert!(asked.contains("dale, con WAL"), "{asked}");
    assert_eq!(times(&asked, "dale"), 1);
    assert_eq!(f.run(), "", "las dos versiones quedaron como conocidas");
}

#[test]
fn a_codex_fork_that_copies_history_is_linked_and_a_paginated_one_is_not() {
    let f = Fixture::new("sess-copies-codex", "nothing");
    let meta = |id: &str, extra: serde_json::Value| {
        let mut payload = json!({"id": id, "cwd": f.cwd()});
        payload
            .as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        json!({"type":"session_meta","payload":payload})
    };
    let user = |at: &str, text: &str| {
        json!({"type":"response_item","timestamp":at,"payload":{"type":"message","role":"user",
            "content":[{"type":"input_text","text":text}]}})
    };
    let path = |name: &str| format!(".codex/sessions/2026/12/05/rollout-{name}.jsonl");
    f.write(
        &path("t1"),
        &[
            meta("t1", json!({})),
            user("2026-12-05T10:00:00Z", "usemos SQLite"),
        ],
    );
    f.run();
    // la copia trae el `session_meta` del padre y las fechas cambiadas
    f.write(
        &path("t2"),
        &[
            meta("t2", json!({"forked_from_id": "t1"})),
            meta("t1", json!({})),
            user("2026-12-06T10:00:00Z", "usemos SQLite"),
            user("2026-12-06T10:01:00Z", "y con WAL"),
        ],
    );
    let asked = f.run();
    assert!(asked.contains("y con WAL") && !asked.contains("usemos SQLite"));
    assert_eq!(
        f.count("SELECT COUNT(*) FROM sources WHERE session = 't2'"),
        1
    );
    // sin historia copiada, escribir lo mismo es un mensaje nuevo
    f.write(
        &path("t3"),
        &[
            meta(
                "t3",
                json!({"forked_from_id": "t1", "history_base": {"ordinal": 4}}),
            ),
            user("2026-12-07T10:00:00Z", "usemos SQLite"),
        ],
    );
    assert!(f.run().contains("usemos SQLite"));
}

#[test]
fn a_forgotten_note_is_not_recreated_by_a_copy_nor_a_correction_overwritten() {
    let f = Fixture::new("sess-copies-forget", "# Base\n- Se eligió SQLite.");
    f.claude("padre", &[f.user("padre", "u1", "usemos SQLite")]);
    f.run();
    let mut store = Store::open(&f.memory().join(DB)).unwrap();
    store
        .write(|c| Ok(c.execute("UPDATE lines SET text = 'Corregida.'", [])?))
        .unwrap();
    f.claude(
        "padre",
        &[
            json!({"type":"system"}),
            f.user("padre", "u1", "usemos SQLite"),
        ],
    );
    assert_eq!(f.run(), "");
    assert_eq!(
        f.count("SELECT COUNT(*) FROM lines WHERE text = 'Corregida.'"),
        1
    );
    store
        .write(|c| {
            store::forget_project(
                c,
                &crate::stats::project_root(&f.tmp.join("repo")).to_string_lossy(),
            )
        })
        .unwrap();
    f.claude("rama", &[f.forked("rama", "padre", "u1", "usemos SQLite")]);
    assert_eq!(f.run(), "");
    assert_eq!(f.count("SELECT COUNT(*) FROM notes"), 0);
}

#[test]
fn a_failure_while_saving_leaves_nothing_half_done() {
    let f = Fixture::new("sess-copies-rollback", "# Base\n- Se eligió SQLite.");
    f.claude("s1", &[f.user("s1", "u1", "usemos SQLite")]);
    let mut store = Store::open(&f.memory().join(DB)).unwrap();
    let break_lines = "CREATE TRIGGER roto BEFORE INSERT ON lines
                       BEGIN SELECT RAISE(ABORT, 'disco lleno'); END";
    store.write(|c| Ok(c.execute_batch(break_lines)?)).unwrap();
    assert!(f.try_run().is_err());
    for table in ["notes", "topics", "messages", "appearances", "sources"] {
        assert_eq!(
            f.count(&format!("SELECT COUNT(*) FROM {table}")),
            0,
            "{table}"
        );
    }
    store
        .write(|c| Ok(c.execute_batch("DROP TRIGGER roto")?))
        .unwrap();
    assert!(f.run().contains("usemos SQLite"));
    assert_eq!(f.count("SELECT COUNT(*) FROM notes"), 1);
}

#[test]
fn a_note_takes_the_first_known_date_of_its_block_or_none() {
    for (name, answered, want) in [
        (
            "sess-copies-dated",
            Some("2026-12-05T10:00:09Z"),
            "2026-12-05T10:00:09Z",
        ),
        ("sess-copies-undated", None, ""),
    ] {
        let f = Fixture::new(name, "# Base\n- Se eligió SQLite.");
        let mut answer = json!({"type":"assistant",
            "message":{"content":[{"type":"text","text":"Listo."}]}});
        if let Some(at) = answered {
            answer["timestamp"] = at.into();
        }
        f.claude(
            "s1",
            &[
                json!({"type":"user","cwd":f.cwd(),"message":{"content":"usemos SQLite"}}),
                answer,
            ],
        );
        f.run();
        let store = Store::open(&f.memory().join(DB)).unwrap();
        let at: String = store
            .conn()
            .query_row("SELECT at FROM notes", [], |r| r.get(0))
            .unwrap();
        assert_eq!(at, want);
    }
}
