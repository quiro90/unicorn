use super::*;
use crate::memory::sessions::llm::tests::{completion, fake_server};
use crate::memory::sessions::pace;
use crate::test_util::TempPath;
use serde_json::json;

/// Un historial de Claude Code de un proyecto en `tmp/repo`.
fn history(tmp: &Path) -> PathBuf {
    let repo = tmp.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    let dir = tmp
        .join("home")
        .join(".claude")
        .join("projects")
        .join("repo");
    std::fs::create_dir_all(&dir).unwrap();
    let cwd = repo.to_string_lossy().to_string();
    let lines = [
        json!({"type":"user","cwd":cwd,"timestamp":"2026-12-05T10:00:00Z",
            "message":{"content":"¿SQLite o Postgres? mi clave es sk-abcdefghijklmnop1234"}}),
        json!({"type":"assistant","message":{"content":[{"type":"text","text":"Propongo SQLite."}]}}),
        json!({"type":"user","timestamp":"2026-12-05T10:01:00Z","message":{"content":"Dale, SQLite."}}),
    ];
    let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
    let path = dir.join("sess1.jsonl");
    std::fs::write(&path, text).unwrap();
    path
}

/// Configuración activa con un servidor y un modelo que existen (archivos vacíos).
fn config(tmp: &Path) -> Sessions {
    let server = tmp.join("llama-server");
    let model = tmp.join("model.gguf");
    std::fs::write(&server, "").unwrap();
    std::fs::write(&model, "").unwrap();
    Sessions {
        enabled: true,
        server: Some(server),
        model: Some(model),
        ..Sessions::default()
    }
}

fn deps<'a>(home: &'a Path, start: &'a dyn Fn(&Sessions, &Path) -> Result<Backend>) -> Deps<'a> {
    Deps {
        home,
        env: &|_| None,
        embed: &|_, _| None,
        start,
        save_args: &|_| panic!("no tenía que cambiar los flags"),
        // una hora después: la sesión de prueba ya está quieta
        now: crate::walk::unix_now() + 3600,
        clock: &|| Duration::ZERO,
        free_ram: None,
        signals: &here,
    }
}

/// La persona está usando la PC.
fn here() -> Signals {
    Signals {
        idle: Some(0),
        power: Power::Ac,
    }
}

/// La persona se fue hace rato y la PC está enchufada.
fn gone() -> Signals {
    Signals {
        idle: Some(pace::AWAY_AFTER.as_secs()),
        power: Power::Ac,
    }
}

/// Un historial de Claude Code de `tmp/repo` con `exchanges` intercambios de unas 1.200
/// palabras: unos cuatro intercambios por bloque.
fn long_history(tmp: &Path, name: &str, exchanges: usize) {
    let repo = tmp.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    let dir = tmp
        .join("home")
        .join(".claude")
        .join("projects")
        .join("repo");
    std::fs::create_dir_all(&dir).unwrap();
    let cwd = repo.to_string_lossy().to_string();
    let words = "palabra ".repeat(600);
    let mut text = String::new();
    for k in 0..exchanges {
        let user = json!({"type":"user","cwd":cwd,"timestamp":"2026-12-05T10:00:00Z",
            "message":{"content":format!("pregunta {k} {words}")}});
        let ai = json!({"type":"assistant",
            "message":{"content":[{"type":"text","text":format!("respuesta {k} {words}")}]}});
        text.push_str(&format!("{user}\n{ai}\n"));
    }
    std::fs::write(dir.join(format!("{name}.jsonl")), text).unwrap();
}

/// Un `start` que cuenta los arranques y siempre responde «nothing».
fn counting_start(
    base: String,
    starts: &std::cell::Cell<usize>,
) -> impl Fn(&Sessions, &Path) -> Result<Backend> + '_ {
    move |_: &Sessions, _: &Path| {
        starts.set(starts.get() + 1);
        Ok(Backend {
            base: base.clone(),
            server: None,
        })
    }
}

fn never(_: &Sessions, _: &Path) -> Result<Backend> {
    panic!("no tenía que levantar el modelo")
}

#[test]
fn off_and_missing_files_do_not_start_anything() {
    let tmp = TempPath::new("sess-run-off");
    let home = tmp.join("home");
    let dir = tmp.join("memory");
    let off = run(&dir, &Sessions::default(), &deps(&home, &never)).unwrap();
    assert_eq!(off.status, RunStatus::Off);
    let mut cfg = config(&tmp);
    cfg.model = Some(tmp.join("falta.gguf"));
    let disabled = run(&dir, &cfg, &deps(&home, &never)).unwrap();
    assert_eq!(disabled.status, RunStatus::Disabled);
    assert_eq!(disabled.reason.as_deref(), Some("model not found"));
    let store = Store::open(&dir.join(DB)).unwrap();
    assert_eq!(last(&store).unwrap().status, RunStatus::Disabled);
}

#[test]
fn a_quiet_session_is_processed_once_and_then_there_is_nothing_new() {
    let tmp = TempPath::new("sess-run-e2e");
    history(&tmp);
    let home = tmp.join("home");
    let dir = tmp.join("memory");
    let cfg = config(&tmp);
    let reply = "# Base\n- Se eligió `SQLite`; `Postgres` quedó descartado.\nTags: sqlite";
    let (base, seen) = fake_server(vec![completion(reply)]);
    let start = move |_: &Sessions, _: &Path| -> Result<Backend> {
        Ok(Backend {
            base: base.clone(),
            server: None,
        })
    };
    let first = run(&dir, &cfg, &deps(&home, &start)).unwrap();
    assert_eq!(first.status, RunStatus::Done);
    assert_eq!(
        (first.blocks, first.notes, first.failed, first.pending),
        (1, 1, 0, 0)
    );
    let sent = seen.lock().unwrap()[0].clone();
    assert!(sent.contains("[secret]") && !sent.contains("sk-abcdef"));
    let store = Store::open(&dir.join(DB)).unwrap();
    let topic: i64 = store
        .conn()
        .query_row("SELECT id FROM topics", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        topics::current_lines(store.conn(), topic).unwrap(),
        vec!["Se eligió `SQLite`; `Postgres` quedó descartado."]
    );
    drop(store);
    // sin cambios en el historial: no levanta el modelo
    let second = run(&dir, &cfg, &deps(&home, &never)).unwrap();
    assert_eq!(second.status, RunStatus::Idle);
}

#[test]
fn a_session_still_being_written_waits() {
    let tmp = TempPath::new("sess-run-wait");
    history(&tmp);
    let home = tmp.join("home");
    let mut d = deps(&home, &never);
    d.now = crate::walk::unix_now();
    let summary = run(&tmp.join("memory"), &config(&tmp), &d).unwrap();
    assert_eq!(summary.status, RunStatus::Idle);
}

#[test]
fn low_battery_skips_and_keeps_the_blocks_pending() {
    let tmp = TempPath::new("sess-run-battery");
    history(&tmp);
    let home = tmp.join("home");
    let mut d = deps(&home, &never);
    let low = || Signals {
        idle: Some(0),
        power: Power::Battery(12),
    };
    d.signals = &low;
    let summary = run(&tmp.join("memory"), &config(&tmp), &d).unwrap();
    assert_eq!(summary.status, RunStatus::Skipped);
    assert_eq!(summary.reason.as_deref(), Some("low battery"));
    assert_eq!(summary.pending, 1);
}

#[test]
fn while_away_the_run_chains_rounds_with_the_model_loaded() {
    let tmp = TempPath::new("sess-run-away");
    long_history(&tmp, "larga", 12);
    let home = tmp.join("home");
    let mut cfg = config(&tmp);
    cfg.max_blocks = 1;
    let (base, _) = fake_server(vec![completion("nothing"); 20]);
    let starts = std::cell::Cell::new(0);
    let start = counting_start(base, &starts);
    let mut d = deps(&home, &start);
    d.signals = &gone;
    let summary = run(&tmp.join("memory"), &cfg, &d).unwrap();
    assert!(summary.blocks >= 2, "{summary:?}");
    assert_eq!(summary.extra_rounds, summary.blocks - 1);
    assert_eq!(summary.pending, 0);
    assert_eq!(starts.get(), 1, "un solo arranque del modelo");
}

#[test]
fn when_the_person_returns_the_run_stops_between_blocks() {
    let tmp = TempPath::new("sess-run-back");
    long_history(&tmp, "larga", 12);
    let home = tmp.join("home");
    let dir = tmp.join("memory");
    let mut cfg = config(&tmp);
    cfg.max_blocks = 1;
    let (base, requests) = fake_server(vec![completion("nothing"); 20]);
    let starts = std::cell::Cell::new(0);
    let start = counting_start(base, &starts);
    // la persona vuelve mientras el modelo procesa el segundo bloque (el de la tanda extra): ese
    // bloque termina y se guarda, y no empieza otro
    let returns = || {
        if requests.lock().unwrap().len() >= 2 {
            here()
        } else {
            gone()
        }
    };
    let mut d = deps(&home, &start);
    d.signals = &returns;
    let summary = run(&dir, &cfg, &d).unwrap();
    assert_eq!((summary.blocks, summary.extra_rounds), (2, 1));
    assert_eq!(requests.lock().unwrap().len(), 2, "no empezó un tercero");
    assert!(summary.pending > 0);
    // lo que quedó sigue en la próxima corrida, desde el offset guardado
    let (base, _) = fake_server(vec![completion("nothing"); 20]);
    let again = counting_start(base, &starts);
    let next = run(&dir, &cfg, &deps(&home, &again)).unwrap();
    assert_eq!(next.blocks, 1);
    assert_eq!(next.pending, summary.pending - 1);
}

#[test]
fn without_the_option_or_past_the_budget_there_is_only_the_base_round() {
    for (while_away, elapsed) in [(false, Duration::ZERO), (true, pace::AWAY_BUDGET)] {
        let tmp = TempPath::new("sess-run-no-extra");
        long_history(&tmp, "larga", 12);
        let home = tmp.join("home");
        let mut cfg = config(&tmp);
        cfg.max_blocks = 1;
        cfg.max_minutes = 1_000;
        cfg.while_away = while_away;
        let (base, _) = fake_server(vec![completion("nothing"); 5]);
        let starts = std::cell::Cell::new(0);
        let start = counting_start(base, &starts);
        let clock = move || elapsed;
        let mut d = deps(&home, &start);
        d.signals = &gone;
        d.clock = &clock;
        let summary = run(&tmp.join("memory"), &cfg, &d).unwrap();
        assert_eq!((summary.blocks, summary.extra_rounds), (1, 0));
        assert!(summary.pending > 0);
    }
}

#[test]
fn a_failed_block_ends_the_run_even_while_away() {
    let tmp = TempPath::new("sess-run-away-fail");
    long_history(&tmp, "larga", 12);
    let home = tmp.join("home");
    let starts = std::cell::Cell::new(0);
    let start = counting_start("http://127.0.0.1:9".into(), &starts);
    let mut d = deps(&home, &start);
    d.signals = &gone;
    let summary = run(&tmp.join("memory"), &config(&tmp), &d).unwrap();
    assert_eq!(
        (summary.blocks, summary.failed, summary.extra_rounds),
        (0, 1, 0)
    );
    assert_eq!(starts.get(), 1);
}

#[cfg(feature = "dev-log")]
#[test]
fn with_dev_log_the_run_leaves_its_timeline() {
    let tmp = TempPath::new("sess-run-pace");
    long_history(&tmp, "larga", 12);
    let home = tmp.join("home");
    let dir = tmp.join("memory");
    let mut cfg = config(&tmp);
    cfg.max_blocks = 1;
    let (base, _) = fake_server(vec![completion("nothing"); 20]);
    let starts = std::cell::Cell::new(0);
    let start = counting_start(base, &starts);
    let mut d = deps(&home, &start);
    d.signals = &gone;
    let (summary, lines) = crate::devlog::capture::events(|| run(&dir, &cfg, &d));
    summary.unwrap();
    assert!(lines.iter().all(|l| l["area"] == "sessions"));
    let events: Vec<&str> = lines.iter().map(|l| l["event"].as_str().unwrap()).collect();
    let first = |e: &str| events.iter().position(|x| *x == e).unwrap();
    assert!(first("start") < first("loaded"));
    assert!(first("loaded") < first("block"));
    assert!(first("block") < first("round"));
    assert!(first("check") < events.len());
    assert_eq!(events.last(), Some(&"stop"));
    assert!(lines[first("check")]["signals"]["power"].is_string());
}

#[test]
fn the_base_round_stops_at_its_minutes() {
    let tmp = TempPath::new("sess-run-minutes");
    long_history(&tmp, "larga", 12);
    let home = tmp.join("home");
    let cfg = config(&tmp);
    let starts = std::cell::Cell::new(0);
    let start = counting_start("http://127.0.0.1:9".into(), &starts);
    // en el borde: ya pasaron los minutos de la tanda base apenas levantado el modelo
    let limit = Duration::from_secs(cfg.max_minutes * 60);
    let clock = move || limit;
    let mut d = deps(&home, &start);
    d.clock = &clock;
    let summary = run(&tmp.join("memory"), &cfg, &d).unwrap();
    assert_eq!((summary.blocks, summary.failed), (0, 0));
    assert!(summary.pending > 0);
    assert_eq!(starts.get(), 1);
}

#[test]
fn load_and_block_times_are_measured_with_the_clock() {
    let tmp = TempPath::new("sess-run-times");
    long_history(&tmp, "larga", 12);
    let home = tmp.join("home");
    let (base, requests) = fake_server(vec![completion("nothing"); 20]);
    let starts = std::cell::Cell::new(0);
    let start = counting_start(base, &starts);
    // el reloj avanza 7 s por arranque del modelo y 100 s por pedido recibido, no por lectura
    let clock = || {
        let requests = requests.lock().unwrap().len() as u64;
        Duration::from_secs(starts.get() as u64 * 7 + requests * 100)
    };
    let mut d = deps(&home, &start);
    d.clock = &clock;
    let summary = run(&tmp.join("memory"), &config(&tmp), &d).unwrap();
    assert!(summary.blocks > 0);
    assert_eq!(summary.load_ms, 7_000);
    assert_eq!(summary.blocks_ms, summary.blocks as u64 * 100_000);
}

#[test]
fn a_failed_block_does_not_advance_and_is_retried_later() {
    let tmp = TempPath::new("sess-run-fail");
    history(&tmp);
    let home = tmp.join("home");
    let dir = tmp.join("memory");
    let cfg = config(&tmp);
    // un servidor que no responde nada
    let start = |_: &Sessions, _: &Path| -> Result<Backend> {
        Ok(Backend {
            base: "http://127.0.0.1:9".into(),
            server: None,
        })
    };
    let failed = run(&dir, &cfg, &deps(&home, &start)).unwrap();
    assert_eq!((failed.blocks, failed.failed), (0, 1));
    let (base, _) = fake_server(vec![completion("nothing")]);
    let ok = move |_: &Sessions, _: &Path| -> Result<Backend> {
        Ok(Backend {
            base: base.clone(),
            server: None,
        })
    };
    let retried = run(&dir, &cfg, &deps(&home, &ok)).unwrap();
    assert_eq!((retried.blocks, retried.notes), (1, 0));
}

#[test]
fn a_crashed_server_steps_down_saves_the_flags_and_retries_the_block() {
    use super::super::calibrate::LADDER;
    use std::sync::Mutex;
    let owned = |r: &[&str]| r.iter().map(|a| a.to_string()).collect::<Vec<_>>();
    let tmp = TempPath::new("sess-run-step");
    history(&tmp);
    let home = tmp.join("home");
    let dir = tmp.join("memory");
    let mut cfg = config(&tmp);
    cfg.args = owned(LADDER[0]);
    let (alive, _) = fake_server(vec![completion("nothing")]);
    // con `-ub 256` el servidor se cae (nadie escucha); con `-ub 128` responde
    let started = Mutex::new(Vec::new());
    let start = |c: &Sessions, _: &Path| -> Result<Backend> {
        started.lock().unwrap().push(c.args.clone());
        let base = if c.args == owned(LADDER[0]) {
            "http://127.0.0.1:9".to_string()
        } else {
            alive.clone()
        };
        Ok(Backend { base, server: None })
    };
    let saved = Mutex::new(Vec::new());
    let save = |a: &[String]| -> Result<()> {
        saved.lock().unwrap().push(a.to_vec());
        Ok(())
    };
    let mut d = deps(&home, &start);
    d.save_args = &save;
    let summary = run(&dir, &cfg, &d).unwrap();
    assert_eq!((summary.blocks, summary.failed), (1, 0));
    assert_eq!(summary.stepped_down, Some(owned(LADDER[1])));
    assert_eq!(*saved.lock().unwrap(), vec![owned(LADDER[1])]);
    assert_eq!(
        *started.lock().unwrap(),
        vec![owned(LADDER[0]), owned(LADDER[1])]
    );
    let store = Store::open(&dir.join(DB)).unwrap();
    let note = store::state(store.conn(), "stepped_down").unwrap().unwrap();
    assert!(note.contains("\"128\""), "{note}");
}

#[test]
fn on_the_last_rung_a_crash_leaves_the_block_for_later() {
    use super::super::calibrate::LADDER;
    let tmp = TempPath::new("sess-run-last-rung");
    history(&tmp);
    let home = tmp.join("home");
    let mut cfg = config(&tmp);
    cfg.args = LADDER[3].iter().map(|a| a.to_string()).collect();
    let start = |_: &Sessions, _: &Path| -> Result<Backend> {
        Ok(Backend {
            base: "http://127.0.0.1:9".into(),
            server: None,
        })
    };
    let summary = run(&tmp.join("memory"), &cfg, &deps(&home, &start)).unwrap();
    assert_eq!((summary.blocks, summary.failed, summary.pending), (0, 1, 0));
    assert_eq!(summary.stepped_down, None);
}

#[test]
fn an_old_history_gets_its_reserved_block_in_the_first_run() {
    let tmp = TempPath::new("sess-run-order");
    let recent = history(&tmp);
    let old = recent.with_file_name("viejo.jsonl");
    std::fs::copy(&recent, &old).unwrap();
    let ten_days = std::time::SystemTime::now() - Duration::from_secs(10 * 86_400);
    std::fs::File::options()
        .write(true)
        .open(&old)
        .unwrap()
        .set_modified(ten_days)
        .unwrap();
    let home = tmp.join("home");
    let dir = tmp.join("memory");
    let mut cfg = config(&tmp);
    cfg.max_blocks = 1;
    let (base, _) = fake_server(vec![completion("nothing")]);
    let start = move |_: &Sessions, _: &Path| -> Result<Backend> {
        Ok(Backend {
            base: base.clone(),
            server: None,
        })
    };
    let summary = run(&dir, &cfg, &deps(&home, &start)).unwrap();
    assert_eq!((summary.blocks, summary.pending), (1, 1));
    let store = Store::open(&dir.join(DB)).unwrap();
    let done: String = store
        .conn()
        .query_row("SELECT path FROM sources WHERE size > 0", [], |r| r.get(0))
        .unwrap();
    assert!(done.ends_with("viejo.jsonl"), "{done}");
}

#[test]
fn what_recall_showed_becomes_an_event() {
    let tmp = TempPath::new("sess-run-events");
    let dir = tmp.join("memory");
    let topic = {
        let mut store = Store::open(&dir.join(DB)).unwrap();
        store
            .write(|c| {
                let p = store::project_id(c, "/r", true)?.unwrap();
                c.execute(
                    "INSERT INTO topics(project, title, tags, updated) VALUES(?1, 'T', '[]', '')",
                    [p],
                )?;
                Ok(c.last_insert_rowid())
            })
            .unwrap()
    };
    let line = serde_json::to_string(&Shown {
        topic,
        session: "s9".into(),
        at: 50,
    })
    .unwrap();
    std::fs::write(dir.join(EVENTS), format!("{line}\nbasura\n")).unwrap();
    let home = tmp.join("home");
    run(&dir, &config(&tmp), &deps(&home, &never)).unwrap();
    let store = Store::open(&dir.join(DB)).unwrap();
    assert_eq!(
        topics::last_retrieved(store.conn(), topic).unwrap(),
        Some(50)
    );
    assert!(!dir.join(EVENTS).exists());
}

#[test]
fn a_batch_left_by_an_interrupted_run_is_integrated_next_time() {
    let tmp = TempPath::new("sess-run-left");
    let dir = tmp.join("memory");
    let topic = {
        let mut store = Store::open(&dir.join(DB)).unwrap();
        store
            .write(|c| {
                let p = store::project_id(c, "/r", true)?.unwrap();
                c.execute(
                    "INSERT INTO topics(project, title, tags, updated) VALUES(?1, 'T', '[]', '')",
                    [p],
                )?;
                Ok(c.last_insert_rowid())
            })
            .unwrap()
    };
    let line = serde_json::to_string(&Shown {
        topic,
        session: "s1".into(),
        at: 70,
    })
    .unwrap();
    // sin registro nuevo: solo el lote que una corrida cortada ya había tomado
    let left = dir.join("sessions-events.1-1.jsonl");
    std::fs::write(&left, format!("{line}\n")).unwrap();
    run(&dir, &config(&tmp), &deps(&tmp.join("home"), &never)).unwrap();
    let store = Store::open(&dir.join(DB)).unwrap();
    assert_eq!(
        topics::last_retrieved(store.conn(), topic).unwrap(),
        Some(70)
    );
    assert!(!left.exists());
}

#[test]
fn the_run_status_keeps_its_json_names_for_the_manager() {
    let summary = Summary {
        status: RunStatus::Skipped,
        ..Summary::default()
    };
    let text = serde_json::to_string(&summary).unwrap();
    assert!(text.contains(r#""status":"skipped""#), "{text}");
    let back: Summary = serde_json::from_str(&text).unwrap();
    assert_eq!(back.status, RunStatus::Skipped);
}
