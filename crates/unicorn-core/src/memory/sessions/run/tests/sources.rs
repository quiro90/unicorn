//! Los clientes de `readers/` en una corrida completa, con historiales armados según su formato.
//! Lo que no debe leerse lleva siempre la palabra `señuelo`.
use std::collections::BTreeMap;

use rusqlite::{Connection, params};
use serde_json::Value;

use super::copies::{Fixture, times};
use super::*;
use crate::memory::sessions::readers::zstd;

const DECOY: &str = "señuelo";
const NOTHING: &str = "nothing";

/// Deja el historial de un cliente con `turns` intercambios del proyecto `repo`.
type Writer = fn(&Fixture, usize);

const CLIENTS: [(&str, Writer); 8] = [
    ("pi", pi),
    ("cline", cline),
    ("hermes", hermes),
    ("openclaw", openclaw),
    ("vscode", vscode),
    ("cursor", cursor_store),
    ("daex", daex),
    ("zed", zed),
];

fn question(turn: usize) -> String {
    format!("pregunta {turn} ")
}

fn answer(turn: usize) -> String {
    format!("respuesta {turn} ")
}

impl Fixture {
    fn home(&self, path: &str) -> PathBuf {
        let path = self.tmp.join("home").join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        path
    }

    fn write_json(&self, path: &str, value: &Value) {
        std::fs::write(self.home(path), value.to_string()).unwrap();
    }

    /// Una base nueva con `schema`: cada escritura la arma entera, como si hubiera crecido.
    fn database(&self, path: &str, schema: &str) -> Connection {
        let path = self.home(path);
        let _ = std::fs::remove_file(&path);
        let conn = Connection::open(path).unwrap();
        conn.execute_batch(schema).unwrap();
        conn
    }

    /// Todo lo que hay en la carpeta personal, para comprobar que leer no escribe.
    fn files(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut found = BTreeMap::new();
        let mut pending = vec![self.tmp.join("home")];
        while let Some(dir) = pending.pop() {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    pending.push(path);
                } else {
                    found.insert(path.clone(), std::fs::read(path).unwrap());
                }
            }
        }
        found
    }

    fn agents(&self) -> Vec<String> {
        let store = Store::open(&self.memory().join(DB)).unwrap();
        let mut stmt = store
            .conn()
            .prepare("SELECT DISTINCT agent FROM messages ORDER BY agent")
            .unwrap();
        let rows = stmt.query_map([], |r| r.get(0)).unwrap();
        rows.map(Result::unwrap).collect()
    }
}

// ---- historiales ----

fn pi_entry(id: &str, parent: &str, role: &str, text: &str) -> Value {
    json!({"type":"message","id":id,"parentId":(!parent.is_empty()).then_some(parent),
        "timestamp":"2026-12-05T10:00:00Z","message":{"role":role,"content":[
            {"type":"thinking","thinking":DECOY},{"type":"text","text":text}]}})
}

fn pi_session(f: &Fixture, id: &str, parent: Option<&str>, entries: &[Value]) {
    let file =
        |id: &str| format!(".pi/agent/sessions/--repo--/2026-12-05T10-00-00-000Z_{id}.jsonl");
    let header = json!({"type":"session","version":3,"id":id,"cwd":f.cwd(),
        "parentSession":parent.map(|p| format!("/antes/{}", file(p)))});
    let lines: Vec<Value> = std::iter::once(header)
        .chain(entries.iter().cloned())
        .collect();
    f.write(&file(id), &lines);
}

fn pi(f: &Fixture, turns: usize) {
    let mut entries = vec![json!({"type":"compaction","id":"c0","parentId":null,"summary":DECOY})];
    let mut last = "c0".to_owned();
    for turn in 1..=turns {
        let (user, ai) = (format!("u{turn}"), format!("a{turn}"));
        entries.push(pi_entry(&user, &last, "user", &question(turn)));
        entries.push(pi_entry(&ai, &user, "assistant", &answer(turn)));
        last = ai;
    }
    pi_session(f, "s1", None, &entries);
}

fn cline_messages(turns: usize) -> Value {
    let messages: Vec<Value> = (1..=turns)
        .flat_map(|turn| {
            [
                json!({"id":format!("u{turn}"),"role":"user","content":[
                    {"type":"tool_result","content":DECOY},{"type":"text","text":question(turn)}]}),
                json!({"id":format!("a{turn}"),"role":"assistant","ts":1_796_464_800_000u64,
                    "content":[{"type":"text","text":answer(turn)}]}),
            ]
        })
        .collect();
    json!({"version":1,"agent":"lead","system_prompt":DECOY,"messages":messages})
}

fn cline(f: &Fixture, turns: usize) {
    f.write_json(
        ".cline/data/sessions/c1/c1.json",
        &json!({"cwd":f.cwd(),"prompt":DECOY}),
    );
    f.write_json(
        ".cline/data/sessions/c1/c1.messages.json",
        &cline_messages(turns),
    );
}

const HERMES: &str = "
    CREATE TABLE system_prompts(prompt TEXT);
    INSERT INTO system_prompts VALUES('señuelo');
    CREATE TABLE sessions(id TEXT, source TEXT, cwd TEXT, parent_session_id TEXT, model_config TEXT);
    CREATE TABLE messages(id INTEGER PRIMARY KEY, session_id TEXT, role TEXT, content TEXT,
        reasoning TEXT DEFAULT 'señuelo', timestamp REAL, message_uid TEXT, observed INTEGER DEFAULT 0,
        active INTEGER DEFAULT 1, compacted INTEGER DEFAULT 0, display_kind TEXT,
        _compressed_summary INTEGER DEFAULT 0);";

fn hermes_session(c: &Connection, id: &str, source: &str, cwd: &str, parent: Option<&str>) {
    c.execute(
        "INSERT INTO sessions VALUES(?1, ?2, ?3, ?4, '{}')",
        params![id, source, cwd, parent],
    )
    .unwrap();
}

fn hermes_message(c: &Connection, session: &str, role: &str, uid: Option<&str>, text: &str) {
    c.execute(
        "INSERT INTO messages(session_id, role, content, timestamp, message_uid)
         VALUES(?1, ?2, ?3, 1796464800.5, ?4)",
        params![session, role, text, uid],
    )
    .unwrap();
}

fn hermes(f: &Fixture, turns: usize) {
    let c = f.database(".hermes/state.db", HERMES);
    hermes_session(&c, "h1", "cli", &f.cwd(), None);
    for turn in 1..=turns {
        hermes_message(&c, "h1", "user", Some(&format!("u{turn}")), &question(turn));
        hermes_message(&c, "h1", "tool", None, DECOY);
        hermes_message(
            &c,
            "h1",
            "assistant",
            Some(&format!("a{turn}")),
            &answer(turn),
        );
    }
}

const OPENCLAW: &str = "
    CREATE TABLE auth_profiles(secret TEXT);
    INSERT INTO auth_profiles VALUES('señuelo');
    CREATE TABLE session_nodes(session_key TEXT, entry_json TEXT, created_via TEXT, spawned_by TEXT,
        project_id TEXT, fork_source_session_id TEXT);
    CREATE TABLE session_windows(session_id TEXT, session_key TEXT, previous_session_id TEXT,
        hook_external_content_source TEXT, chat_type TEXT, channel TEXT);
    CREATE TABLE transcript_events(session_id TEXT, seq INTEGER, event_json TEXT, event_zstd BLOB,
        created_at INTEGER);";

fn openclaw_session(c: &Connection, id: &str, via: &str, project: &str, channel: Option<&str>) {
    c.execute(
        "INSERT INTO session_nodes VALUES(?1, '{\"systemPrompt\":\"señuelo\"}', ?2, NULL, ?3, NULL)",
        params![id, via, project],
    )
    .unwrap();
    c.execute(
        "INSERT INTO session_windows VALUES(?1, ?1, NULL, NULL, 'direct', ?2)",
        params![id, channel],
    )
    .unwrap();
}

/// Los eventos pares van comprimidos, como los largos de OpenClaw.
fn openclaw_events(c: &Connection, id: &str, events: &[Value]) {
    for (seq, event) in events.iter().enumerate() {
        let text = event.to_string();
        let packed = (seq % 2 == 0).then(|| zstd::encode(text.as_bytes()));
        c.execute(
            "INSERT INTO transcript_events VALUES(?1, ?2, ?3, ?4, 1796464800000)",
            params![id, seq as i64, packed.is_none().then_some(text), packed],
        )
        .unwrap();
    }
}

fn openclaw_header(f: &Fixture, id: &str) -> Value {
    json!({"type":"session","id":id,"cwd":f.cwd()})
}

const OPENCLAW_DB: &str = ".openclaw/agents/main/agent/openclaw-agent.sqlite";

fn openclaw(f: &Fixture, turns: usize) {
    let c = f.database(OPENCLAW_DB, OPENCLAW);
    openclaw_session(&c, "o1", "operator", "repo", None);
    let mut events = vec![openclaw_header(f, "o1")];
    let mut last = String::new();
    for turn in 1..=turns {
        let (user, ai) = (format!("u{turn}"), format!("a{turn}"));
        events.push(pi_entry(&user, &last, "user", &question(turn)));
        events.push(pi_entry(&ai, &user, "assistant", &answer(turn)));
        events.push(
            json!({"type":"custom_message","id":format!("x{turn}"),"parentId":ai,"content":DECOY}),
        );
        last = ai;
    }
    openclaw_events(&c, "o1", &events);
}

fn uri(path: &str) -> String {
    let path = path.replace('\\', "/").replace(':', "%3A");
    format!("file:///{}", path.trim_start_matches('/'))
}

fn vscode_request(turn: usize, response: Value) -> Value {
    json!({"requestId":format!("r{turn}"),"timestamp":1_796_464_800_000u64,
        "message":{"text":question(turn),"parts":[]},"variableData":{"variables":[DECOY]},
        "response":response})
}

fn vscode(f: &Fixture, turns: usize) {
    const SPACE: &str = "AppData/Roaming/Code/User/workspaceStorage/w1";
    f.write_json(
        &format!("{SPACE}/workspace.json"),
        &json!({"folder":uri(&f.cwd())}),
    );
    let mut lines = vec![
        json!({"kind":0,"v":{"version":3,"sessionId":"v1","requests":[],"customTitle":"a"}}),
        json!({"kind":1,"k":["customTitle"],"v":DECOY}),
    ];
    for turn in 1..=turns {
        let start = json!([{"kind":"thinking","value":DECOY},{"value":"respuesta "}]);
        lines.push(json!({"kind":2,"k":["requests"],"v":[vscode_request(turn, start)]}));
        lines.push(json!({"kind":2,"k":["requests",turn - 1,"response"],"v":[{"value":format!("{turn} ")}]}));
    }
    f.write(&format!("{SPACE}/chatSessions/v1.jsonl"), &lines);
}

fn cursor_database(f: &Fixture, id: &str, messages: &[Value]) {
    let dir = format!(".cursor/chats/hash/{id}");
    f.write_json(
        &format!("{dir}/meta.json"),
        &json!({"cwd":f.cwd(),"title":DECOY}),
    );
    let c = f.database(
        &format!("{dir}/store.db"),
        "CREATE TABLE meta(key TEXT, value TEXT); CREATE TABLE blobs(id TEXT, data BLOB);",
    );
    let hex = |bytes: &[u8]| -> String { bytes.iter().map(|b| format!("{b:02x}")).collect() };
    let blob = |id: &[u8], data: &[u8]| {
        c.execute("INSERT INTO blobs VALUES(?1, ?2)", params![hex(id), data])
            .unwrap();
    };
    let mut root = Vec::new();
    for (at, message) in messages.iter().enumerate() {
        let id = [at as u8 + 1; 32];
        blob(&id, message.to_string().as_bytes());
        root.extend([0x0a, 32]);
        root.extend(id);
    }
    blob(&[0xee; 32], &root);
    let meta = json!({"agentId":id,"latestRootBlobId":hex(&[0xee; 32])}).to_string();
    c.execute("INSERT INTO meta VALUES('0', ?1)", [hex(meta.as_bytes())])
        .unwrap();
}

fn cursor_store(f: &Fixture, turns: usize) {
    let mut messages = vec![
        json!({"role":"system","content":DECOY}),
        json!({"role":"user","content":"<user_info>señuelo</user_info>"}),
    ];
    for turn in 1..=turns {
        let typed = format!("<user_query>\n{}\n</user_query>", question(turn));
        messages.push(json!({"role":"user","content":[{"type":"text","text":typed}]}));
        messages.push(json!({"role":"assistant","content":[
            {"type":"reasoning","text":DECOY},{"type":"text","text":answer(turn)}]}));
    }
    cursor_database(f, "k1", &messages);
    // SQLite crece de a páginas: entre dos turnos seguidos solo cambia la fecha
    let store = std::fs::File::options()
        .write(true)
        .open(f.home(".cursor/chats/hash/k1/store.db"))
        .unwrap();
    let at = std::time::UNIX_EPOCH + Duration::from_secs(1_796_464_800 + turns as u64);
    store.set_modified(at).unwrap();
}

fn cursor_transcript(f: &Fixture, id: &str, texts: &[(&str, &str)]) {
    // la carpeta va en la línea: reconstruirla por el nombre depende del disco
    let lines: Vec<Value> = texts
        .iter()
        .map(|(role, text)| {
            json!({"role":role,"cwd":f.cwd(),"message":{"content":[{"type":"text","text":text}]}})
        })
        .collect();
    f.write(
        &format!(".cursor/projects/p/agent-transcripts/{id}/{id}.jsonl"),
        &lines,
    );
}

/// Registra el proyecto en DAEX y guarda un chat con los metadatos dados.
fn daex_chat(f: &Fixture, metadata: &Value, events: &[Value]) {
    f.write_json(
        ".daex/projects.json",
        &json!({"version":2,"projects":[{"rootPath":f.cwd()}]}),
    );
    let daex = f.tmp.join("repo").join(".ade");
    let lines: String = events
        .iter()
        .map(|event| {
            let line = json!({"sessionId":"d1","timestamp":"2026-12-05T10:00:00Z","event":event});
            format!("{line}\n")
        })
        .collect();
    for (path, text) in [
        ("cache/chat-sessions/d1.json", metadata.to_string()),
        ("transcripts/chat/d1.jsonl", lines),
    ] {
        let path = daex.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
}

fn daex(f: &Fixture, turns: usize) {
    let events: Vec<Value> = (1..=turns)
        .flat_map(|turn| {
            let (id, ai) = (format!("m{turn}"), answer(turn));
            let (start, end) = ai.split_at(4);
            [
                json!({"type":"user_message","text":question(turn)}),
                json!({"type":"reasoning","text":DECOY}),
                json!({"type":"text","messageId":id,"text":start}),
                json!({"type":"text","messageId":id,"text":end}),
            ]
        })
        .collect();
    daex_chat(f, &json!({"version":2}), &events);
}

const ZED: &str = "CREATE TABLE threads(id TEXT, summary TEXT, updated_at TEXT, data_type TEXT,
    data BLOB, parent_id TEXT, folder_paths TEXT);";

fn zed_thread(turns: usize, version: &str) -> String {
    let messages: Vec<Value> = (1..=turns)
        .flat_map(|turn| {
            [
                json!({"User":{"id":format!("z{turn}"),"content":[
                    {"Text":question(turn)},{"Mention":{"uri":"file","content":DECOY}}]}}),
                json!({"Agent":{"content":[{"Thinking":{"text":DECOY}},{"Text":answer(turn)}],
                    "tool_results":{"t":DECOY}}}),
                json!("Resume"),
            ]
        })
        .collect();
    json!({"version":version,"title":DECOY,"messages":messages}).to_string()
}

fn zed_row(c: &Connection, id: &str, kind: &str, data: &[u8], parent: Option<&str>, dirs: &str) {
    c.execute(
        "INSERT INTO threads VALUES(?1, 'señuelo', '2026-12-05T10:00:00.5+00:00', ?2, ?3, ?4, ?5)",
        params![id, kind, data, parent, dirs],
    )
    .unwrap();
}

fn zed(f: &Fixture, turns: usize) {
    let c = f.database("AppData/Local/Zed/threads/threads.db", ZED);
    let data = zstd::encode(zed_thread(turns, "0.3.0").as_bytes());
    zed_row(&c, "z1", "zstd", &data, None, &f.cwd());
}

// ---- lo común a todos ----

#[test]
fn each_client_is_read_once_and_then_only_its_new_turn() {
    for (agent, write) in CLIENTS {
        let f = Fixture::new(&format!("sess-src-{agent}"), NOTHING);
        write(&f, 1);
        let before = f.files();
        let asked = f.run();
        assert_eq!(times(&asked, "pregunta 1"), 1, "{agent}: {asked}");
        assert_eq!(times(&asked, "respuesta 1"), 1, "{agent}: {asked}");
        assert!(!asked.contains(DECOY), "{agent}: {asked}");
        assert!(f.files() == before, "{agent}: leer cambió sus archivos");
        assert_eq!(f.agents(), [agent]);
        assert_eq!(f.count("SELECT COUNT(*) FROM messages"), 2, "{agent}");
        assert_eq!(f.run(), "", "{agent}: sin cambios");
        write(&f, 2);
        let asked = f.run();
        assert_eq!(times(&asked, "pregunta 2"), 1, "{agent}: {asked}");
        assert_eq!(times(&asked, "pregunta 1"), 0, "{agent}: {asked}");
        assert_eq!(f.run(), "", "{agent}");
    }
}

#[test]
fn a_damaged_client_does_not_stop_the_others_and_is_read_once_repaired() {
    for (damaged, _) in CLIENTS {
        let f = Fixture::new(&format!("sess-src-damaged-{damaged}"), NOTHING);
        for (_, write) in CLIENTS {
            write(&f, 1);
        }
        let whole = f.files();
        let own = |path: &&PathBuf| {
            let path = path.to_string_lossy().replace('\\', "/");
            let folder = match damaged {
                "vscode" => "/Code/",
                "zed" => "/Zed/",
                other => &format!("/.{other}/"),
            };
            path.contains(folder)
        };
        for path in whole.keys().filter(own) {
            let content = &whole[path];
            std::fs::write(path, &content[..content.len() / 3]).unwrap();
        }
        f.run();
        let others = f.agents();
        assert!(!others.contains(&damaged.to_owned()), "{damaged}");
        assert_eq!(others.len(), CLIENTS.len() - 1, "{damaged}: {others:?}");
        for (path, content) in &whole {
            std::fs::write(path, content).unwrap();
        }
        f.run();
        assert_eq!(f.agents().len(), CLIENTS.len(), "{damaged}");
    }
}

#[test]
fn an_excluded_project_gives_nothing_from_any_client() {
    let f = Fixture::new("sess-src-excluded", NOTHING);
    let root = crate::stats::project_root(&f.tmp.join("repo"));
    Store::open(&f.memory().join(DB))
        .unwrap()
        .write(|c| store::set_excluded(c, &root.to_string_lossy(), true))
        .unwrap();
    for (_, write) in CLIENTS {
        write(&f, 1);
    }
    assert_eq!(f.run(), "");
    assert_eq!(f.count("SELECT COUNT(*) FROM messages"), 0);
}

#[test]
fn notes_of_the_new_clients_are_found_by_recall() {
    use crate::memory::sessions::recall::{Query, recall};
    let f = Fixture::new("sess-src-recall", "# Base\n- Se eligió SQLite.");
    // la pregunta de Cline no tiene fecha: vale la de la respuesta
    cline(&f, 1);
    f.run();
    let root = crate::stats::project_root(&f.tmp.join("repo"));
    let day = crate::calendar::parse_date("2026-12-05");
    let found = |since, until| {
        let query = Query {
            text: Some("SQLite"),
            since,
            until,
            project: &root.to_string_lossy(),
            session: "",
            limits: crate::config::Recall::default(),
        };
        recall(
            &f.memory(),
            &query,
            &|_| None,
            crate::memory::recent::Recent::load(&f.memory(), 120),
            0,
        )
        .contains("Se eligió SQLite.")
    };
    assert!(found(None, None));
    assert!(found(day, day));
    assert!(!found(day.map(|d| d + 1), None));
}

#[test]
fn a_listed_session_is_not_opened_again_to_know_if_it_changed() {
    use crate::memory::sessions::readers::{discover, stamp};
    let f = Fixture::new("sess-src-one-open", NOTHING);
    for write in [hermes, openclaw, zed] {
        write(&f, 1);
    }
    let found = discover(&f.tmp.join("home"), &|_| None);
    assert_eq!(found.len(), 3);
    for source in found {
        std::fs::remove_file(source.path()).unwrap();
        assert_eq!(stamp(&source).unwrap().1, 1_796_464_800, "{source:?}");
    }
}

#[test]
fn a_busy_base_or_an_unknown_schema_is_read_later() {
    for (agent, db, write) in [
        ("hermes", ".hermes/state.db", hermes as Writer),
        ("openclaw", OPENCLAW_DB, openclaw),
    ] {
        let f = Fixture::new(&format!("sess-src-busy-{agent}"), NOTHING);
        drop(f.database(db, "CREATE TABLE sessions(id TEXT);"));
        assert_eq!(f.run(), "", "{agent}: otro esquema");
        write(&f, 1);
        let client = Connection::open(f.home(db)).unwrap();
        client.execute_batch("BEGIN EXCLUSIVE").unwrap();
        assert_eq!(f.run(), "", "{agent}: ocupada");
        client.execute_batch("COMMIT").unwrap();
        assert_eq!(times(&f.run(), "pregunta 1"), 1, "{agent}");
    }
}

// ---- Pi ----

#[test]
fn pi_branches_share_the_common_part_and_do_not_continue_each_other() {
    let f = Fixture::new("sess-src-pi-tree", NOTHING);
    let mut entries = vec![
        pi_entry("u1", "", "user", "tramo comun"),
        pi_entry("a1", "u1", "assistant", "respuesta comun"),
        pi_entry("u2", "a1", "user", "alternativa uno"),
        pi_entry("u3", "a1", "user", "alternativa dos"),
    ];
    pi_session(&f, "s1", None, &entries);
    f.run();
    let asked = f.asked();
    assert_eq!(asked.len(), 2, "un bloque por rama");
    assert!(asked[0].contains("tramo comun") && asked[0].contains("alternativa uno"));
    assert!(asked[1].contains("alternativa dos") && !asked[1].contains("comun"));
    entries.push(pi_entry("u4", "a1", "user", "alternativa tres"));
    pi_session(&f, "s1", None, &entries);
    let asked = f.run();
    assert!(asked.contains("alternativa tres") && !asked.contains("alternativa uno"));
}

#[test]
fn a_pi_fork_in_another_file_is_extracted_once_in_both_orders() {
    let common = pi_entry("u1", "", "user", "tramo comun");
    for (name, order) in [("a", [0, 1]), ("b", [1, 0])] {
        let f = Fixture::new(&format!("sess-src-pi-fork-{name}"), NOTHING);
        let write = |which: usize| match which {
            0 => {
                let own = pi_entry("u2", "u1", "user", "sigue el padre");
                pi_session(&f, "s1", None, &[common.clone(), own]);
            }
            _ => {
                let own = pi_entry("u9", "u1", "user", "sigue la copia");
                pi_session(&f, "s2", Some("s1"), &[common.clone(), own]);
            }
        };
        let mut asked = String::new();
        for which in order {
            write(which);
            asked.push_str(&f.run());
        }
        for text in ["tramo comun", "sigue el padre", "sigue la copia"] {
            assert_eq!(times(&asked, text), 1, "{text}: {asked}");
        }
    }
}

// ---- Cline ----

#[test]
fn a_cline_file_being_written_waits_and_profiles_and_equal_texts_are_kept() {
    let f = Fixture::new("sess-src-cline", NOTHING);
    cline(&f, 2);
    let path = f.home(".cline/data/sessions/c1/c1.messages.json");
    let whole = std::fs::read(&path).unwrap();
    std::fs::write(&path, &whole[..whole.len() / 2]).unwrap();
    assert_eq!(f.run(), "");
    std::fs::write(&path, &whole).unwrap();
    assert_eq!(times(&f.run(), "pregunta"), 2);

    // sin sus metadatos no se sabe de qué proyecto es; al llegar, se lee
    let same = |id: &str| json!({"id":id,"role":"user","content":[{"type":"text","text":"dale"}]});
    let messages = json!({"version":1,"agent":"lead","messages":[same("m1"), same("m2")]});
    f.write_json(".cline/data/sessions/c2/c2.messages.json", &messages);
    assert_eq!(f.run(), "");
    f.write_json(".cline/data/sessions/c2/c2.json", &json!({"cwd":f.cwd()}));
    assert_eq!(times(&f.run(), "dale"), 2);

    let subagent = json!({"version":1,"agent":"subagent","messages":[same("m9")]});
    f.write_json(".cline/data/sessions/c3/c3.messages.json", &subagent);
    f.write_json(".cline/data/sessions/c3/c3.json", &json!({"cwd":f.cwd()}));
    assert_eq!(f.run(), "");
}

// ---- Hermes y OpenClaw ----

#[test]
fn only_development_sessions_of_hermes_with_their_own_folder_count() {
    let f = Fixture::new("sess-src-hermes-origin", NOTHING);
    let home = f.tmp.join("home").to_string_lossy().to_string();
    let c = f.database(".hermes/state.db", HERMES);
    for (id, source, cwd) in [
        ("chat", "telegram", f.cwd()),
        ("tarea", "cron", f.cwd()),
        ("sin", "cli", String::new()),
        ("comun", "cli", home),
    ] {
        hermes_session(&c, id, source, &cwd, None);
        hermes_message(&c, id, "user", Some(id), DECOY);
    }
    hermes_session(&c, "mismo", "cli", &f.cwd(), None);
    hermes_message(&c, "mismo", "user", Some("u1"), "trabajo principal");
    // otro perfil con el mismo ID de sesión
    let c = f.database(".hermes/profiles/otro/state.db", HERMES);
    f.write_json(".hermes/profiles/otro/config.yaml", &json!({}));
    hermes_session(&c, "mismo", "tui", &f.cwd(), None);
    hermes_message(&c, "mismo", "user", Some("u2"), "trabajo del perfil");
    let asked = f.run();
    assert!(asked.contains("trabajo principal") && asked.contains("trabajo del perfil"));
    assert!(!asked.contains(DECOY), "{asked}");
}

#[test]
fn a_compacted_hermes_session_keeps_one_copy_of_each_message() {
    let f = Fixture::new("sess-src-hermes-split", NOTHING);
    let c = f.database(".hermes/state.db", HERMES);
    hermes_session(&c, "h1", "cli", &f.cwd(), None);
    for uid in [Some("u1"), None] {
        hermes_message(&c, "h1", "user", uid, &format!("archivado {uid:?}"));
    }
    c.execute("UPDATE messages SET active = 0, compacted = 1", [])
        .unwrap();
    for uid in [Some("u1"), None] {
        hermes_message(&c, "h1", "user", uid, &format!("archivado {uid:?}"));
    }
    hermes_message(&c, "h1", "user", Some("x"), DECOY);
    c.execute("UPDATE messages SET active = 0 WHERE message_uid = 'x'", [])
        .unwrap();
    // la sesión siguiente arranca con una copia
    hermes_session(&c, "h2", "cli", &f.cwd(), Some("h1"));
    hermes_message(&c, "h2", "user", Some("u1"), "archivado Some(\"u1\")");
    hermes_message(&c, "h2", "user", Some("u3"), "lo que sigue");
    let asked = f.run();
    assert_eq!(times(&asked, "archivado"), 2, "{asked}");
    assert_eq!(times(&asked, "lo que sigue"), 1);
    assert!(!asked.contains(DECOY), "lo deshecho no cuenta");
}

#[test]
fn only_openclaw_sessions_of_a_project_count() {
    let f = Fixture::new("sess-src-openclaw-origin", NOTHING);
    let c = f.database(OPENCLAW_DB, OPENCLAW);
    for (id, via, project, channel) in [
        ("privado", "operator", "repo", Some("telegram")),
        ("tarea", "cron", "repo", None),
        ("comun", "operator", "workspace:main", None),
    ] {
        openclaw_session(&c, id, via, project, channel);
        let said = pi_entry("u1", "", "user", DECOY);
        openclaw_events(&c, id, &[openclaw_header(&f, id), said]);
    }
    // movida a un proyecto sin que se sepa su carpeta: queda la común del agente
    openclaw_session(&c, "movida", "operator", "repo", None);
    let workspace = f.home(".openclaw/workspace").to_string_lossy().to_string();
    let header = json!({"type":"session","id":"movida","cwd":workspace});
    openclaw_events(&c, "movida", &[header, pi_entry("u1", "", "user", DECOY)]);
    assert_eq!(f.run(), "");
}

#[test]
fn a_rewritten_openclaw_entry_is_the_same_message() {
    let f = Fixture::new("sess-src-openclaw-rewrite", NOTHING);
    let c = f.database(OPENCLAW_DB, OPENCLAW);
    openclaw_session(&c, "o1", "operator", "repo", Some("webchat"));
    let replaces = |mut entry: Value, id: &str| {
        entry["supersedesEntryId"] = id.into();
        entry
    };
    openclaw_events(
        &c,
        "o1",
        &[
            openclaw_header(&f, "o1"),
            pi_entry("u1", "", "user", "primer pedido"),
            pi_entry("u2", "u1", "user", "segundo pedido"),
            replaces(pi_entry("u3", "u1", "user", "segundo pedido"), "u2"),
            replaces(pi_entry("u4", "u1", "user", "segundo pedido"), "u3"),
            pi_entry("u5", "u4", "user", "tercer pedido"),
        ],
    );
    let asked = f.run();
    for text in ["primer pedido", "segundo pedido", "tercer pedido"] {
        assert_eq!(times(&asked, text), 1, "{text}: {asked}");
    }
}

// ---- VS Code ----

#[test]
fn a_vscode_answer_in_progress_is_read_again_when_it_ends() {
    let f = Fixture::new("sess-src-vscode", NOTHING);
    vscode(&f, 1);
    f.run();
    let path = f.home("AppData/Roaming/Code/User/workspaceStorage/w1/chatSessions/v1.jsonl");
    let end = json!({"kind":2,"k":["requests",0,"response"],"v":[{"value":"y terminada"}]});
    let log = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, format!("{log}{end}\n")).unwrap();
    let asked = f.run();
    assert_eq!(times(&asked, "respuesta 1 y terminada"), 1, "{asked}");
    assert!(!asked.contains("pregunta 1"));
    // un espacio con varias carpetas no dice de cuál es el chat
    let space = "AppData/Roaming/Code/User/workspaceStorage/w1/workspace.json";
    f.write_json(space, &json!({"workspace":uri("/a/b.code-workspace")}));
    vscode(&f, 1);
    f.write_json(space, &json!({"workspace":uri("/a/b.code-workspace")}));
    f.write_json(
        "AppData/Roaming/Code/User/workspaceStorage/w1/chatSessions/v2.jsonl",
        &json!({"kind":0,"v":{"version":3,"sessionId":"v2","requests":[vscode_request(7, json!([]))]}}),
    );
    assert_eq!(f.run(), "");
}

// ---- Cursor ----

#[test]
fn both_cursor_stores_of_a_chat_count_once_and_add_what_each_has() {
    let user = |text: &str| json!({"role":"user","content":[{"type":"text","text":text}]});
    for (name, order) in [("a", [0, 1]), ("b", [1, 0])] {
        let f = Fixture::new(&format!("sess-src-cursor-{name}"), NOTHING);
        let write = |which: usize| match which {
            0 => cursor_transcript(&f, "k1", &[("user", "comun"), ("user", "transcripto")]),
            _ => cursor_database(&f, "k1", &[user("comun"), user("guardado")]),
        };
        let mut asked = String::new();
        for which in order {
            write(which);
            asked.push_str(&f.run());
        }
        for text in ["comun", "transcripto", "guardado"] {
            assert_eq!(times(&asked, text), 1, "{text}: {asked}");
        }
        // igual texto en otra conversación no es una copia
        cursor_database(&f, "k2", &[user("comun")]);
        assert_eq!(times(&f.run(), "comun"), 1);
    }
}

// ---- DAEX ----

fn codex_thread(f: &Fixture, texts: &[(&str, &str, &str)]) {
    let mut lines = vec![json!({"type":"session_meta","payload":{"id":"t1","cwd":f.cwd()}})];
    lines.extend(texts.iter().map(|(role, kind, text)| {
        json!({"type":"response_item","timestamp":"2026-12-05T10:00:01Z","payload":{
            "type":"message","role":role,"content":[{"type":kind,"text":text}]}})
    }));
    f.write(".codex/sessions/2026/12/05/rollout-t1.jsonl", &lines);
}

#[test]
fn a_daex_chat_over_codex_is_extracted_once_in_both_orders() {
    let sent = "[DAEX launch directive]\nDAEX launched this session in lane 'x'.\n\n\
                User request:\nagregá el login";
    for (name, order) in [("a", [0, 1]), ("b", [1, 0])] {
        let f = Fixture::new(&format!("sess-src-daex-{name}"), NOTHING);
        let write = |which: usize| match which {
            0 => codex_thread(
                &f,
                &[
                    ("user", "input_text", sent),
                    ("assistant", "output_text", "Hecho con OAuth."),
                    ("user", "input_text", "sigue en codex"),
                ],
            ),
            _ => daex_chat(
                &f,
                &json!({"version":2,"provider":"codex","threadId":"t1"}),
                &[
                    json!({"type":"user_message","text":"agregá el login"}),
                    json!({"type":"text","itemId":"i1","text":"Hecho con "}),
                    json!({"type":"text","itemId":"i1","text":"OAuth."}),
                    json!({"type":"user_message","text":"sigue en daex"}),
                ],
            ),
        };
        let mut asked = String::new();
        for which in order {
            write(which);
            asked.push_str(&f.run());
        }
        for text in [
            "agregá el login",
            "Hecho con OAuth.",
            "sigue en codex",
            "sigue en daex",
        ] {
            assert_eq!(times(&asked, text), 1, "{text}: {asked}");
        }
        assert!(!asked.contains("launch directive"));
        assert_eq!(f.count("SELECT COUNT(*) FROM messages"), 4);
        assert_eq!(f.count("SELECT COUNT(*) FROM appearances"), 6);
    }
}

#[test]
fn a_daex_chat_in_a_worktree_belongs_to_it() {
    let f = Fixture::new("sess-src-daex-lane", NOTHING);
    let lane = f.tmp.join("repo/.ade/worktrees/login");
    std::fs::create_dir_all(&lane).unwrap();
    std::fs::write(lane.join(".git"), "gitdir: x").unwrap();
    daex_chat(
        &f,
        &json!({"laneId":"l1"}),
        &[json!({"type":"user_message","text":"en la rama"})],
    );
    let c = Connection::open(f.tmp.join("repo/.ade/ade.db")).unwrap();
    c.execute_batch("CREATE TABLE lanes(id TEXT, worktree_path TEXT)")
        .unwrap();
    c.execute(
        "INSERT INTO lanes VALUES('l1', ?1)",
        [lane.to_string_lossy()],
    )
    .unwrap();
    assert!(f.run().contains("en la rama"));
    let root = crate::stats::project_root(&lane);
    let store = Store::open(&f.memory().join(DB)).unwrap();
    assert!(
        store::project_id(store.conn(), &root.to_string_lossy(), false)
            .unwrap()
            .is_some()
    );
}

#[test]
fn a_daex_chat_waits_until_its_worktree_and_links_can_be_read() {
    let f = Fixture::new("sess-src-daex-wait", NOTHING);
    let lane = f.tmp.join("repo/.ade/worktrees/login");
    std::fs::create_dir_all(&lane).unwrap();
    std::fs::write(lane.join(".git"), "gitdir: x").unwrap();
    daex_chat(
        &f,
        &json!({"laneId":"l1"}),
        &[json!({"type":"user_message","text":"en la rama"})],
    );
    let db = Connection::open(f.tmp.join("repo/.ade/ade.db")).unwrap();
    db.execute_batch("CREATE TABLE lanes(id TEXT, worktree_path TEXT); BEGIN EXCLUSIVE")
        .unwrap();
    db.execute(
        "INSERT INTO lanes VALUES('l1', ?1)",
        [lane.to_string_lossy()],
    )
    .unwrap();
    assert_eq!(f.run(), "", "base ocupada");
    db.execute_batch("COMMIT").unwrap();

    let metadata = f.tmp.join("repo/.ade/cache/chat-sessions/d1.json");
    let whole = std::fs::read(&metadata).unwrap();
    std::fs::write(&metadata, &whole[..whole.len() / 2]).unwrap();
    assert_eq!(f.run(), "", "metadatos a medio escribir");

    std::fs::write(&metadata, whole).unwrap();
    assert!(f.run().contains("en la rama"));
    assert_eq!(f.count("SELECT COUNT(*) FROM messages"), 1);
}

// ---- Zed ----

#[test]
fn a_bad_zed_thread_only_loses_itself() {
    let f = Fixture::new("sess-src-zed", NOTHING);
    let c = f.database("AppData/Local/Zed/threads/threads.db", ZED);
    let decoy = zed_thread(1, "0.3.0").replace("pregunta 1", DECOY);
    let packed = zstd::encode(decoy.as_bytes());
    let cwd = f.cwd();
    zed_row(
        &c,
        "cortado",
        "zstd",
        &packed[..packed.len() / 2],
        None,
        &cwd,
    );
    zed_row(&c, "otro tipo", "xz", &packed, None, &cwd);
    zed_row(&c, "subagente", "zstd", &packed, Some("z"), &cwd);
    zed_row(
        &c,
        "varias",
        "zstd",
        &packed,
        None,
        &format!("{cwd}\n/otra"),
    );
    zed_row(&c, "sin carpeta", "zstd", &packed, None, "");
    let old = decoy.replace("0.3.0", "0.2.0");
    zed_row(&c, "vieja", "json", old.as_bytes(), None, &cwd);
    zed_row(
        &c,
        "plano",
        "json",
        zed_thread(1, "0.3.0").as_bytes(),
        None,
        &cwd,
    );
    let asked = f.run();
    assert_eq!(times(&asked, "pregunta 1"), 1, "{asked}");
    assert!(!asked.contains(DECOY), "{asked}");
}
