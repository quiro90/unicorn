mod copies;
mod sources;

use super::*;
use crate::memory::sessions::cloud::Reply;
use crate::memory::sessions::engine::LOCAL;
use crate::memory::sessions::llm::tests::{completion, fake_server};
use crate::memory::sessions::pace;
use crate::system::Power;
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
        cloud: None,
        start,
        save_args: &|_| panic!("no tenía que cambiar los flags"),
        // una hora después: la sesión de prueba ya está quieta
        now: crate::walk::unix_now() + 3600,
        clock: &|| Duration::ZERO,
        free_ram: &|| None,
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
    assert!(sent.contains("<hidden key>") && !sent.contains("sk-abcdef"));
    let store = Store::open(&dir.join(DB)).unwrap();
    let topic: i64 = store
        .conn()
        .query_row("SELECT id FROM topics", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        topics::lines(store.conn(), topic).unwrap(),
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

/// Un cloud que responde «nothing» las primeras `times` veces y después no puede.
fn cloud_for(times: usize) -> impl Fn(&str, &str) -> Option<Reply> {
    let asked = std::cell::Cell::new(0);
    move |_, _| {
        asked.set(asked.get() + 1);
        (asked.get() <= times).then(|| Reply {
            provider: "cloudflare",
            text: "nothing".into(),
        })
    }
}

fn engines(summary: &Summary) -> Vec<(&str, usize)> {
    let engines = summary.engines.iter();
    engines.map(|(by, blocks)| (by.as_str(), *blocks)).collect()
}

#[test]
fn with_a_healthy_cloud_the_local_model_is_never_started() {
    let tmp = TempPath::new("sess-run-cloud");
    long_history(&tmp, "larga", 12);
    let home = tmp.join("home");
    let cloud = cloud_for(usize::MAX);
    let mut d = deps(&home, &never);
    d.cloud = Some(&cloud);
    // ni la RAM ni la batería del modelo local importan
    d.free_ram = &|| Some(0);
    let summary = run(&tmp.join("memory"), &config(&tmp), &d).unwrap();
    assert_eq!(summary.status, RunStatus::Done);
    assert!(summary.blocks >= 2 && summary.pending == 0, "{summary:?}");
    assert_eq!(engines(&summary), [("cloudflare", summary.blocks)]);
    assert_eq!(summary.load_ms, 0);

    // apagada, no se le pide nada a nadie
    let off = run(&tmp.join("otra"), &Sessions::default(), &d).unwrap();
    assert_eq!(off.status, RunStatus::Off);
}

#[test]
fn cloud_notes_are_saved_and_checked_like_the_local_ones() {
    let tmp = TempPath::new("sess-run-cloud-notes");
    history(&tmp);
    let home = tmp.join("home");
    let dir = tmp.join("memory");
    let cloud = |_: &str, input: &str| {
        assert!(input.contains("<hidden key>") && !input.contains("sk-abcdef"));
        Some(Reply {
            provider: "groq",
            text: "# Base\n- Se eligió `SQLite`.".into(),
        })
    };
    let mut d = deps(&home, &never);
    d.cloud = Some(&cloud);
    let summary = run(&dir, &config(&tmp), &d).unwrap();
    assert_eq!((summary.blocks, summary.notes), (1, 1));
    // guardado una vez: la próxima corrida no tiene nada que pedir
    assert_eq!(
        run(&dir, &config(&tmp), &d).unwrap().status,
        RunStatus::Idle
    );
}

#[test]
fn card_and_cvv_are_masked_before_local_and_cloud_models() {
    for use_cloud in [false, true] {
        let tmp = TempPath::new(if use_cloud {
            "sess-run-card-cloud"
        } else {
            "sess-run-card-local"
        });
        let repo = tmp.join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        let claude_dir = tmp.join("home/.claude/projects/repo");
        std::fs::create_dir_all(&claude_dir).unwrap();
        let cwd = repo.to_string_lossy().to_string();
        let l1 = json!({"type":"user","cwd":cwd,"timestamp":"2026-12-05T10:00:00Z",
            "message":{"content":"pagá con 4111-1111-1111-1111 08/28 456 por favor"}});
        let l2 = json!({"type":"assistant","timestamp":"2026-12-05T10:00:05Z",
            "message":{"content":[{"type":"text","text":"Recibido."}]}});
        std::fs::write(claude_dir.join("s.jsonl"), format!("{l1}\n{l2}\n")).unwrap();

        let home = tmp.join("home");
        let dir = tmp.join("memory");
        let cfg = config(&tmp);
        if use_cloud {
            let cloud = |_: &str, input: &str| {
                assert!(input.contains("<hidden card>"), "{input}");
                assert!(!input.contains("4111"), "{input}");
                assert!(!input.contains("08/28"), "{input}");
                assert!(!input.contains("456"), "{input}");
                Some(Reply {
                    provider: "groq",
                    text: "nothing".into(),
                })
            };
            let mut d = deps(&home, &never);
            d.cloud = Some(&cloud);
            assert_eq!(run(&dir, &cfg, &d).unwrap().blocks, 1);
        } else {
            let (base, seen) = fake_server(vec![completion("nothing")]);
            let start = move |_: &Sessions, _: &Path| -> Result<Backend> {
                Ok(Backend {
                    base: base.clone(),
                    server: None,
                })
            };
            assert_eq!(run(&dir, &cfg, &deps(&home, &start)).unwrap().blocks, 1);
            let sent = seen.lock().unwrap()[0].clone();
            assert!(sent.contains("<hidden card>"), "{sent}");
            assert!(!sent.contains("4111"), "{sent}");
            assert!(!sent.contains("08/28"), "{sent}");
            assert!(!sent.contains("456"), "{sent}");
        }
    }
}

#[test]
fn when_the_cloud_gives_up_the_same_block_goes_to_the_local_model() {
    let tmp = TempPath::new("sess-run-cloud-local");
    long_history(&tmp, "larga", 12);
    let home = tmp.join("home");
    let (base, requests) = fake_server(vec![completion("nothing"); 20]);
    let starts = std::cell::Cell::new(0);
    let start = counting_start(base, &starts);
    let cloud = cloud_for(1);
    let mut d = deps(&home, &start);
    d.cloud = Some(&cloud);
    let summary = run(&tmp.join("memory"), &config(&tmp), &d).unwrap();
    assert!(summary.blocks >= 3 && summary.pending == 0, "{summary:?}");
    assert_eq!(
        engines(&summary),
        [("cloudflare", 1), (LOCAL, summary.blocks - 1)]
    );
    assert_eq!(starts.get(), 1);
    assert_eq!(requests.lock().unwrap().len(), summary.blocks - 1);
}

#[test]
fn without_room_for_the_local_model_what_the_cloud_did_stays() {
    let tmp = TempPath::new("sess-run-cloud-ram");
    long_history(&tmp, "larga", 12);
    let home = tmp.join("home");
    let dir = tmp.join("memory");
    let cloud = cloud_for(1);
    let mut d = deps(&home, &never);
    d.cloud = Some(&cloud);
    d.free_ram = &|| Some(0);
    let summary = run(&dir, &config(&tmp), &d).unwrap();
    assert_eq!(
        (summary.status, summary.blocks, summary.failed),
        (RunStatus::Done, 1, 0)
    );
    assert_eq!(summary.reason.as_deref(), Some("not enough free RAM"));
    assert!(summary.pending > 0);
    // lo que quedó sigue en la próxima corrida, sin repetir lo hecho
    let rest = cloud_for(usize::MAX);
    d.cloud = Some(&rest);
    assert_eq!(
        run(&dir, &config(&tmp), &d).unwrap().blocks,
        summary.pending
    );
}

#[test]
fn a_local_model_that_does_not_start_leaves_the_reason() {
    let tmp = TempPath::new("sess-run-no-start");
    history(&tmp);
    let home = tmp.join("home");
    let start = |_: &Sessions, _: &Path| -> Result<Backend> { anyhow::bail!("sin GPU") };
    let summary = run(&tmp.join("memory"), &config(&tmp), &deps(&home, &start)).unwrap();
    assert_eq!((summary.status, summary.pending), (RunStatus::Skipped, 1));
    assert!(summary.reason.unwrap().contains("sin GPU"));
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
    // en el borde: ya pasaron los minutos de la tanda base; el modelo ni se levanta
    let limit = Duration::from_secs(cfg.max_minutes * 60);
    let clock = move || limit;
    let mut d = deps(&home, &start);
    d.clock = &clock;
    let summary = run(&tmp.join("memory"), &cfg, &d).unwrap();
    assert_eq!((summary.blocks, summary.failed), (0, 0));
    assert!(summary.pending > 0);
    assert_eq!(starts.get(), 0);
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

#[test]
fn discarding_an_old_version_clears_pending_session_events_and_keeps_relations() {
    let tmp = TempPath::new("sess-run-old-events");
    let dir = tmp.join("memory");
    std::fs::create_dir_all(&dir).unwrap();
    {
        let c = rusqlite::Connection::open(dir.join(DB)).unwrap();
        c.execute_batch("CREATE TABLE legacy(x); PRAGMA user_version = 99;")
            .unwrap();
    }
    std::fs::write(dir.join("relations.db"), "relaciones").unwrap();
    std::fs::write(dir.join("events.jsonl"), "archivos\n").unwrap();
    let stale = serde_json::to_string(&Shown {
        topic: 1,
        session: "old-sess".into(),
        at: 50,
    })
    .unwrap();
    std::fs::write(dir.join(EVENTS), format!("{stale}\n")).unwrap();
    let batch_file = dir.join("sessions-events.1-1.jsonl");
    std::fs::write(&batch_file, format!("{stale}\n")).unwrap();

    // una corrida sin modelo ya inicializa la base nueva: tiene que borrar los eventos viejos
    // en el mismo descarte, sin esperar a `integrate_events`
    let mut missing_cfg = config(&tmp);
    missing_cfg.model = Some(tmp.join("falta.gguf"));
    let disabled = run(&dir, &missing_cfg, &deps(&tmp.join("home"), &never)).unwrap();
    assert_eq!(disabled.status, RunStatus::Disabled);
    assert!(
        !dir.join(EVENTS).exists(),
        "sessions-events.jsonl debió vaciarse"
    );
    assert!(!batch_file.exists(), "el lote viejo debió vaciarse");
    assert_eq!(
        std::fs::read_to_string(dir.join("relations.db")).unwrap(),
        "relaciones"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("events.jsonl")).unwrap(),
        "archivos\n"
    );
}

#[test]
fn rewritten_source_waiting_two_runs_does_not_reprocess_seen_messages() {
    let tmp = TempPath::new("sess-repro-waiting-reread");
    let path = history(&tmp);
    let home = tmp.join("home");
    let dir = tmp.join("memory");
    let cfg = config(&tmp);
    let (base, seen) = fake_server(vec![
        completion("# Base\n- Primera tanda."),
        completion("# Base\n- Segunda tanda."),
    ]);
    let start = move |_: &Sessions, _: &Path| -> Result<Backend> {
        Ok(Backend {
            base: base.clone(),
            server: None,
        })
    };
    assert_eq!(run(&dir, &cfg, &deps(&home, &start)).unwrap().blocks, 1);
    assert_eq!(seen.lock().unwrap().len(), 1);

    // se reescribe el archivo (cambia head_hash) sumando un intercambio nuevo, aún activo
    let repo = tmp.join("repo").to_string_lossy().to_string();
    let rewritten = [
        json!({"type":"system","subtype":"init","cwd":repo}),
        json!({"type":"user","cwd":repo,"timestamp":"2026-12-05T10:00:00Z",
            "message":{"content":"¿SQLite o Postgres? mi clave es sk-abcdefghijklmnop1234"}}),
        json!({"type":"assistant","message":{"content":[{"type":"text","text":"Propongo SQLite."}]}}),
        json!({"type":"user","timestamp":"2026-12-05T10:01:00Z","message":{"content":"Dale, SQLite."}}),
        json!({"type":"user","cwd":repo,"timestamp":"2026-12-05T10:10:00Z",
            "message":{"content":"Agreguemos índices compuestos."}}),
        json!({"type":"assistant","message":{"content":[{"type":"text","text":"Índice listo."}]}}),
    ];
    let text: String = rewritten.iter().map(|l| format!("{l}\n")).collect();
    std::fs::write(&path, text).unwrap();
    let mtime = crate::memory::explore::modified(&path);

    // pasa dos corridas en espera (aún no lleva 10 min quieta)
    for wait in [10, 20] {
        let mut d = deps(&home, &never);
        d.now = mtime + wait;
        assert_eq!(run(&dir, &cfg, &d).unwrap().status, RunStatus::Idle);
    }

    // tercera corrida tras quedar quieta: solo el intercambio nuevo debe llegar al modelo
    let mut d = deps(&home, &start);
    d.now = mtime + 700;
    assert_eq!(run(&dir, &cfg, &d).unwrap().blocks, 1);
    let calls = seen.lock().unwrap();
    assert_eq!(calls.len(), 2);
    assert!(
        !calls[1].contains("Postgres"),
        "reprocesó el intercambio viejo tras esperar en relectura: {}",
        calls[1]
    );
    assert!(calls[1].contains("índices compuestos"));
}

#[test]
fn interrupted_reread_with_pending_blocks_keeps_filtering_seen_messages() {
    let tmp = TempPath::new("sess-repro-pending-reread");
    let repo = tmp.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    let claude_dir = tmp.join("home/.claude/projects/repo");
    std::fs::create_dir_all(&claude_dir).unwrap();
    let cwd = repo.to_string_lossy().to_string();
    let pad = "relleno ".repeat(2600);
    let path = claude_dir.join("s.jsonl");

    let e1_u = json!({"type":"user","cwd":cwd,"timestamp":"2026-12-05T10:00:00Z",
        "message":{"content":format!("viejo bloque uno {pad}")}});
    let e1_a = json!({"type":"assistant","message":{"content":[{"type":"text","text":format!("resp uno {pad}")}]}});
    let e2_u = json!({"type":"user","cwd":cwd,"timestamp":"2026-12-05T10:05:00Z",
        "message":{"content":format!("viejo bloque dos {pad}")}});
    let e2_a = json!({"type":"assistant","message":{"content":[{"type":"text","text":format!("resp dos {pad}")}]}});
    std::fs::write(&path, format!("{e1_u}\n{e1_a}\n{e2_u}\n{e2_a}\n")).unwrap();

    let home = tmp.join("home");
    let dir = tmp.join("memory");
    let mut cfg = config(&tmp);
    cfg.while_away = false;
    let (base, seen) = fake_server(vec![completion("nothing"); 10]);
    let start = move |_: &Sessions, _: &Path| -> Result<Backend> {
        Ok(Backend {
            base: base.clone(),
            server: None,
        })
    };
    assert_eq!(run(&dir, &cfg, &deps(&home, &start)).unwrap().blocks, 2);
    assert_eq!(seen.lock().unwrap().len(), 2);

    // se reescribe con un bloque nuevo al principio y otro bloque nuevo al final, con max_blocks = 1
    let n1_u = json!({"type":"user","cwd":cwd,"timestamp":"2026-12-05T09:50:00Z",
        "message":{"content":format!("nuevo inicio {pad}")}});
    let n1_a = json!({"type":"assistant","message":{"content":[{"type":"text","text":format!("resp inicio {pad}")}]}});
    let n2_u = json!({"type":"user","cwd":cwd,"timestamp":"2026-12-05T10:15:00Z",
        "message":{"content":format!("nuevo final {pad}")}});
    let n2_a = json!({"type":"assistant","message":{"content":[{"type":"text","text":format!("resp final {pad}")}]}});
    std::fs::write(
        &path,
        format!("{n1_u}\n{n1_a}\n{e1_u}\n{e1_a}\n{e2_u}\n{e2_a}\n{n2_u}\n{n2_a}\n"),
    )
    .unwrap();

    cfg.max_blocks = 1;
    let r1 = run(&dir, &cfg, &deps(&home, &start)).unwrap();
    assert_eq!(r1.blocks, 1);
    let r2 = run(&dir, &cfg, &deps(&home, &start)).unwrap();
    assert_eq!(r2.blocks, 1);
    assert_eq!(r2.pending, 0, "no deben quedar bloques viejos reencolados");
    let calls = seen.lock().unwrap();
    assert_eq!(calls.len(), 4);
    assert!(!calls[2].contains("viejo bloque") && !calls[3].contains("viejo bloque"));
}

#[test]
fn reread_recognizes_censored_and_truncated_messages_and_grown_replies() {
    let tmp = TempPath::new("sess-repro-redact-cut-grow");
    let repo = tmp.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    let claude_dir = tmp.join("home/.claude/projects/repo");
    std::fs::create_dir_all(&claude_dir).unwrap();
    let cwd = repo.to_string_lossy().to_string();
    let huge = format!("gigante {}", "palabra ".repeat(5200));
    let path = claude_dir.join("s.jsonl");

    let l1 = json!({"type":"user","cwd":cwd,"timestamp":"2026-12-05T10:00:00Z",
        "message":{"content":"secreto sk-abcdefghijklmnop1234"}});
    let l2 = json!({"type":"assistant","timestamp":"2026-12-05T10:00:05Z",
        "message":{"content":[{"type":"text","text":"Parte inicial."}]}});
    let l3 = json!({"type":"user","cwd":cwd,"timestamp":"2026-12-05T10:01:00Z",
        "message":{"content":huge}});
    let l4 = json!({"type":"assistant","timestamp":"2026-12-05T10:01:05Z",
        "message":{"content":[{"type":"text","text":"Recibido."}]}});
    std::fs::write(&path, format!("{l1}\n{l2}\n{l3}\n{l4}\n")).unwrap();

    let home = tmp.join("home");
    let dir = tmp.join("memory");
    let cfg = config(&tmp);
    let (base, seen) = fake_server(vec![completion("nothing"); 10]);
    let start = move |_: &Sessions, _: &Path| -> Result<Backend> {
        Ok(Backend {
            base: base.clone(),
            server: None,
        })
    };
    run(&dir, &cfg, &deps(&home, &start)).unwrap();
    let before = seen.lock().unwrap().len();

    // la primera respuesta creció con un segundo bloque de asistente y el archivo se reescribió
    let head = json!({"type":"system","subtype":"init","cwd":cwd});
    let l2_extra = json!({"type":"assistant","timestamp":"2026-12-05T10:00:06Z",
        "message":{"content":[{"type":"text","text":"Ampliación nueva de la respuesta."}]}});
    std::fs::write(
        &path,
        format!("{head}\n{l1}\n{l2}\n{l2_extra}\n{l3}\n{l4}\n"),
    )
    .unwrap();

    run(&dir, &cfg, &deps(&home, &start)).unwrap();
    let calls = seen.lock().unwrap();
    assert_eq!(
        calls.len(),
        before + 1,
        "solo debe enviarse la ampliación nueva"
    );
    let last_call = calls.last().unwrap();
    assert!(last_call.contains("Ampliación nueva"));
    assert!(!last_call.contains("Parte inicial."), "{last_call}");
    assert!(!last_call.contains("<hidden key>"), "{last_call}");
    assert!(!last_call.contains("gigante"), "{last_call}");
}

#[test]
fn two_identical_undated_messages_in_one_source_are_both_kept_on_reread() {
    let tmp = TempPath::new("sess-repro-undated-dup");
    let repo = tmp.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    let claude_dir = tmp.join("home/.claude/projects/repo");
    std::fs::create_dir_all(&claude_dir).unwrap();
    let cwd = repo.to_string_lossy().to_string();
    let path = claude_dir.join("s.jsonl");

    let u = json!({"type":"user","cwd":cwd,"message":{"content":"seguí adelante"}});
    let a1 = json!({"type":"assistant","message":{"content":[{"type":"text","text":"Primer paso hecho."}]}});
    std::fs::write(&path, format!("{u}\n{a1}\n")).unwrap();

    let home = tmp.join("home");
    let dir = tmp.join("memory");
    let cfg = config(&tmp);
    let (base, seen) = fake_server(vec![completion("nothing"); 5]);
    let start = move |_: &Sessions, _: &Path| -> Result<Backend> {
        Ok(Backend {
            base: base.clone(),
            server: None,
        })
    };
    run(&dir, &cfg, &deps(&home, &start)).unwrap();
    assert_eq!(seen.lock().unwrap().len(), 1);

    let head = json!({"type":"system","subtype":"init","cwd":cwd});
    let a2 = json!({"type":"assistant","message":{"content":[{"type":"text","text":"Segundo paso hecho."}]}});
    std::fs::write(&path, format!("{head}\n{u}\n{a1}\n{u}\n{a2}\n")).unwrap();

    run(&dir, &cfg, &deps(&home, &start)).unwrap();
    let calls = seen.lock().unwrap();
    assert_eq!(calls.len(), 2);
    assert!(
        calls[1].contains("seguí adelante") && calls[1].contains("Segundo paso hecho."),
        "la segunda aparición sin fecha no debe omitirse: {}",
        calls[1]
    );
}

#[test]
fn distinct_sessions_of_copilot_minimax_and_antigravity_have_distinct_ids() {
    use crate::memory::history::{Agent, Source};
    use crate::memory::sessions::readers::agents::session;

    let session_id = |source: &Source| session(source.agent, source.path()).id;
    let tmp = TempPath::new("sess-repro-ids");
    let cop1 = Source::file(
        Agent::Copilot,
        tmp.join(".copilot/session-state/cop-1/events.jsonl"),
    );
    let cop2 = Source::file(
        Agent::Copilot,
        tmp.join(".copilot/session-state/cop-2/events.jsonl"),
    );
    assert_ne!(session_id(&cop1), session_id(&cop2));

    let mm1_dir = tmp.join(".minimax/v2/sessions/2026/12/01/dir-1");
    let mm2_dir = tmp.join(".minimax/v2/sessions/2026/12/01/dir-2");
    std::fs::create_dir_all(&mm1_dir).unwrap();
    std::fs::create_dir_all(&mm2_dir).unwrap();
    std::fs::write(mm1_dir.join("manifest.json"), r#"{"sessionId":"mvs_1"}"#).unwrap();
    std::fs::write(mm2_dir.join("manifest.json"), r#"{"sessionId":"mvs_2"}"#).unwrap();
    let mm1 = Source::file(Agent::MiniMax, mm1_dir.join("messages.jsonl"));
    let mm2 = Source::file(Agent::MiniMax, mm2_dir.join("messages.jsonl"));
    assert_eq!(session_id(&mm1), "mvs_1");
    assert_eq!(session_id(&mm2), "mvs_2");

    let ag1 = Source::file(
        Agent::Antigravity,
        tmp.join(".gemini/antigravity/brain/conv-1/.system_generated/logs/transcript.jsonl"),
    );
    let ag2 = Source::file(
        Agent::Antigravity,
        tmp.join(".gemini/antigravity/brain/conv-2/.system_generated/logs/transcript.jsonl"),
    );
    assert_eq!(session_id(&ag1), "conv-1");
    assert_eq!(session_id(&ag2), "conv-2");
}

#[test]
fn source_with_two_projects_first_excluded_processes_only_the_second() {
    let tmp = TempPath::new("sess-repro-two-projects");
    let repo1 = tmp.join("repo1");
    let repo2 = tmp.join("repo2");
    std::fs::create_dir_all(repo1.join(".git")).unwrap();
    std::fs::create_dir_all(repo2.join(".git")).unwrap();
    let r1 = crate::stats::project_root(&repo1)
        .to_string_lossy()
        .to_string();
    let r2 = crate::stats::project_root(&repo2)
        .to_string_lossy()
        .to_string();

    let dir = tmp.join("memory");
    {
        let mut s = Store::open(&dir.join(DB)).unwrap();
        s.write(|c| store::set_excluded(c, &r1, true)).unwrap();
    }

    let claude_dir = tmp.join("home/.claude/projects/mixed");
    std::fs::create_dir_all(&claude_dir).unwrap();
    let lines = [
        json!({"type":"user","cwd":r1,"timestamp":"2026-12-05T10:00:00Z",
            "message":{"content":"Secreto del proyecto excluido"}}),
        json!({"type":"assistant","cwd":r1,"message":{"content":[{"type":"text","text":"Omitir esto."}]}}),
        json!({"type":"user","cwd":r2,"timestamp":"2026-12-05T10:05:00Z",
            "message":{"content":"Usemos SQLite en repo2."}}),
        json!({"type":"assistant","cwd":r2,"message":{"content":[{"type":"text","text":"Elegido SQLite en repo2."}]}}),
    ];
    let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
    std::fs::write(claude_dir.join("mixed.jsonl"), text).unwrap();

    let home = tmp.join("home");
    let cfg = config(&tmp);
    let (base, seen) = fake_server(vec![completion("# Base\n- Se eligió `SQLite` en repo2.")]);
    let start = move |_: &Sessions, _: &Path| -> Result<Backend> {
        Ok(Backend {
            base: base.clone(),
            server: None,
        })
    };
    let summary = run(&dir, &cfg, &deps(&home, &start)).unwrap();
    assert_eq!((summary.blocks, summary.notes), (1, 1));
    let calls = seen.lock().unwrap();
    assert_eq!(calls.len(), 1);
    assert!(!calls[0].contains("excluido") && calls[0].contains("repo2"));

    // el avance cubrió toda la fuente: la siguiente corrida no tiene nada pendiente
    assert_eq!(
        run(&dir, &cfg, &deps(&home, &never)).unwrap().status,
        RunStatus::Idle
    );
}

/// El Manager arma con esto el campo del tope.
#[test]
fn the_status_carries_the_budget_range() {
    let dir = std::env::temp_dir().join("unicorn-status-without-a-database");
    let shown = serde_json::to_value(status(&dir, &Sessions::default()).unwrap()).unwrap();
    assert_eq!(shown["budget_mb"], 500);
    assert_eq!(
        (&shown["budget_min"], &shown["budget_max"]),
        (&300.into(), &3072.into())
    );
}
