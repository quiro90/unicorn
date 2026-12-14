//! Medición (`unicorn admin sessions-eval`): el mismo camino que la corrida real sobre
//! sesiones elegidas, con una base nueva en la carpeta de salida (nunca toca la real). Deja
//! `blocks.jsonl` (lo que se mandó, lo que respondió el modelo y los tiempos), `notes.md` (los
//! temas con todas sus notas), `grading.csv` para calificar a mano y los números para `report.md`.
use std::io::Write;
use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::Serialize;

use super::super::history::{self, Agent};
use super::block;
use super::llm::Chat;
use super::pipeline::{self, Embed, Origin};
use super::readers;
use super::ready::BLOCK_WORDS;
use super::redact::redact;
use super::store::{self, Store};
use super::topics;
use super::transcript::{Message, Role};

/// Bloques fallidos seguidos tras los que la medición se corta.
const MAX_FAILED_IN_A_ROW: usize = 2;
/// Una sesión con menos mensajes del usuario no tiene de qué destilar.
const MIN_USER_MESSAGES: usize = 2;
/// Proyecto único de la base de medición: los temas se agrupan entre todas las sesiones.
const PROJECT: &str = "eval";

/// Qué se mide.
#[derive(Debug, Clone)]
pub struct Options {
    /// Carpeta de usuario donde están `.claude*` y `.codex`.
    pub home: PathBuf,
    /// Sesiones por id o una parte (Codex nombra `rollout-<fecha>-<id>`). Vacío = las últimas
    /// `last` del proyecto.
    pub sessions: Vec<String>,
    pub project: Option<PathBuf>,
    pub last: usize,
    pub distill: bool,
    pub out: PathBuf,
}

/// Números de una medición.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Summary {
    pub sessions: Vec<String>,
    pub blocks: usize,
    pub words_in: usize,
    pub words_sent: usize,
    pub words_stored: usize,
    pub topics: usize,
    pub notes: usize,
    pub lines: usize,
    /// Fragmentos entre comillas invertidas y los que no están en la conversación.
    pub code: usize,
    pub code_unverified: usize,
    pub ignored_blocks: usize,
    pub failed_blocks: usize,
    pub retries: usize,
    pub block_ms: Vec<u64>,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub prompt_per_second: Vec<f64>,
    pub predicted_per_second: Vec<f64>,
    pub blink: bool,
}

/// Lo que queda de un bloque en `blocks.jsonl`.
#[derive(Serialize)]
struct BlockLog<'a> {
    session: &'a str,
    block: usize,
    words: usize,
    words_sent: usize,
    topics: Vec<String>,
    input: &'a str,
    reply: &'a str,
    error: Option<String>,
    retries: usize,
    ms: u64,
    prompt_tokens: u64,
    completion_tokens: u64,
}

/// Corre la medición y escribe sus archivos en `opts.out`. `progress` recibe una línea por
/// bloque.
pub fn evaluate(
    opts: &Options,
    chat: &Chat,
    embed: Embed,
    mut progress: impl FnMut(&str),
) -> Result<Summary> {
    std::fs::create_dir_all(&opts.out)
        .with_context(|| format!("cannot create {}", opts.out.display()))?;
    let db = opts.out.join("sessions.db");
    let _ = crate::index::remove_db(&db);
    let mut store = Store::open(&db)?;
    let project =
        store.write(|c| Ok(store::project_id(c, PROJECT, true)?.expect("recién creado")))?;
    let chosen = choose_sessions(opts)?;
    let mut blocks_log = std::fs::File::create(opts.out.join("blocks.jsonl"))?;
    let mut summary = Summary {
        blink: embed("", &["probe".to_string()]).is_some(),
        ..Summary::default()
    };
    let mut failed_in_a_row = 0;
    'sessions: for Chosen {
        agent,
        session,
        messages,
    } in &chosen
    {
        summary.sessions.push(session.clone());
        let blocks = block::split(messages, BLOCK_WORDS);
        let origin = Origin {
            agent: agent.name(),
            session,
        };
        for (n, block) in blocks.iter().enumerate() {
            let out = pipeline::extract_block(block, &origin, chat, embed, opts.distill);
            let notes = out.notes.len();
            let mut topics = Vec::new();
            store.write(|c| {
                for note in out.notes.iter().cloned() {
                    let saved = topics::save(c, project, note, topics::JOIN)?;
                    topics.push(match saved.joined {
                        Some(score) => format!("topic {} ({score:.2})", saved.topic),
                        None => format!("topic {} (new)", saved.topic),
                    });
                }
                store::tick(c, project)
            })?;
            summary.blocks += 1;
            summary.words_in += block.words();
            summary.words_sent += out.words_sent;
            summary.ignored_blocks += usize::from(out.error.is_none() && notes == 0);
            summary.failed_blocks += usize::from(out.error.is_some());
            summary.retries += out.retries;
            summary.block_ms.push(out.elapsed.as_millis() as u64);
            summary.prompt_tokens += out.prompt_tokens;
            summary.completion_tokens += out.completion_tokens;
            summary.prompt_per_second.extend(out.prompt_per_second);
            summary
                .predicted_per_second
                .extend(out.predicted_per_second);
            let log = BlockLog {
                session,
                block: n + 1,
                words: block.words(),
                words_sent: out.words_sent,
                topics,
                input: &out.input,
                reply: &out.reply,
                error: out.error.clone(),
                retries: out.retries,
                ms: out.elapsed.as_millis() as u64,
                prompt_tokens: out.prompt_tokens,
                completion_tokens: out.completion_tokens,
            };
            writeln!(blocks_log, "{}", serde_json::to_string(&log)?)?;
            progress(&format!(
                "{session} block {}/{}: {} words, {notes} notes{}{}, {:.1}s",
                n + 1,
                blocks.len(),
                block.words(),
                if out.error.is_none() && notes == 0 {
                    ", nothing"
                } else {
                    ""
                },
                if out.error.is_some() { ", error" } else { "" },
                out.elapsed.as_secs_f64()
            ));
            // un servidor caído hace fallar todo lo que sigue: mejor frenar y decirlo
            failed_in_a_row = if out.error.is_some() {
                failed_in_a_row + 1
            } else {
                0
            };
            if failed_in_a_row >= MAX_FAILED_IN_A_ROW {
                progress(&format!(
                    "stopping: {failed_in_a_row} blocks failed in a row (is the server down?)"
                ));
                break 'sessions;
            }
        }
    }
    let views = all_topics(&store, project)?;
    count(&views, &mut summary);
    std::fs::write(opts.out.join("notes.md"), render(&views))?;
    std::fs::write(opts.out.join("grading.csv"), grading_csv(&views))?;
    Ok(summary)
}

/// Todos los temas de la medición.
fn all_topics(store: &Store, project: i64) -> Result<Vec<topics::TopicView>> {
    let ids: Vec<i64> = {
        let mut stmt = store
            .conn()
            .prepare("SELECT id FROM topics WHERE project = ?1 ORDER BY id")?;
        let rows = stmt.query_map([project], |r| r.get(0))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    let mut out = Vec::new();
    for id in ids {
        out.extend(topics::view(store.conn(), id)?);
    }
    Ok(out)
}

fn count(views: &[topics::TopicView], s: &mut Summary) {
    let w = block::words;
    s.topics = views.len();
    for v in views {
        for n in &v.notes {
            s.notes += 1;
            s.lines += n.lines.len();
            s.code_unverified += n.unverified.len();
            s.words_stored += n.lines.iter().map(|l| w(&l.text)).sum::<usize>();
        }
    }
    s.words_stored += views.iter().map(|v| w(&v.title)).sum::<usize>();
    // cada fragmento entre comillas invertidas abre y cierra
    s.code = views
        .iter()
        .flat_map(|v| &v.notes)
        .flat_map(|n| &n.lines)
        .map(|l| l.text.matches('`').count() / 2)
        .sum();
}

/// `notes.md`: cada tema con todas sus notas.
fn render(views: &[topics::TopicView]) -> String {
    let mut out = String::new();
    for v in views {
        out.push_str(&format!(
            "# {}\n<!-- topic {} · {} notes · tags: {} -->\n\n",
            v.title,
            v.id,
            v.notes.len(),
            v.tags.join(", ")
        ));
        for n in &v.notes {
            let when = super::extract::when(&n.at).unwrap_or_default();
            out.push_str(&format!(
                "## {when} · {} · {}\n",
                n.agent,
                short(&n.session)
            ));
            for l in &n.lines {
                out.push_str(&format!("- {}\n", l.text));
            }
            if !n.unverified.is_empty() {
                out.push_str(&format!(
                    "<!-- not in the conversation: {} -->\n",
                    n.unverified.join(", ")
                ));
            }
            out.push('\n');
        }
        out.push_str("---\n\n");
    }
    out
}

fn short(session: &str) -> String {
    session.chars().take(8).collect()
}

/// Una nota por fila; las dos últimas columnas las completa quien califica.
fn grading_csv(views: &[topics::TopicView]) -> String {
    let mut out = String::from(
        "topic,lines,not in the conversation,session,at,verdict (ok|wrong|invented|noise|missing decision),comment\n",
    );
    for v in views {
        for n in &v.notes {
            let lines: Vec<String> = n.lines.iter().map(|l| format!("- {}", l.text)).collect();
            let row = [
                v.title.as_str(),
                &lines.join("\n"),
                &n.unverified.join(" | "),
                &n.session,
                &n.at,
                "",
                "",
            ];
            let cells: Vec<String> = row.iter().map(|c| csv_cell(c)).collect();
            out.push_str(&cells.join(","));
            out.push('\n');
        }
    }
    out
}

fn csv_cell(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\"\""))
}

/// Un historial elegido, con sus mensajes ya censurados.
struct Chosen {
    agent: Agent,
    session: String,
    messages: Vec<Message>,
}

/// Los historiales elegidos, en orden cronológico.
fn choose_sessions(opts: &Options) -> Result<Vec<Chosen>> {
    let mut sources = readers::discover(&opts.home, &history::real_env);
    // las más recientes primero: sin lista explícita se leen solo hasta juntar `last`
    sources.sort_by_key(|s| std::cmp::Reverse(readers::stamp(s).map(|(_, modified)| modified)));
    let root = opts.project.as_deref().map(crate::stats::project_root);
    let mut chosen = Vec::new();
    for source in sources {
        // un historial a medio escribir o de otra versión no corta la medición
        let Ok(read) = readers::read(&source, 0) else {
            continue;
        };
        let session = read.session.id;
        let is_named = |name: &String| session.contains(name.as_str());
        if !opts.sessions.is_empty() && !opts.sessions.iter().any(is_named) {
            continue;
        }
        let mut messages = read.messages;
        let users = messages.iter().filter(|m| m.role == Role::User).count();
        if users < MIN_USER_MESSAGES {
            continue;
        }
        if let Some(root) = &root
            && opts.sessions.is_empty()
            && messages
                .first()
                .is_none_or(|m| crate::stats::project_root(&m.cwd) != *root)
        {
            continue;
        }
        for m in &mut messages {
            m.text = redact(&m.text);
        }
        chosen.push(Chosen {
            agent: source.agent,
            session,
            messages,
        });
        if opts.sessions.is_empty() && chosen.len() >= opts.last {
            break;
        }
    }
    chosen.sort_by(|a, b| first_at(&a.messages).cmp(first_at(&b.messages)));
    Ok(chosen)
}

fn first_at(messages: &[Message]) -> &str {
    messages.first().map_or("", |m| m.at.as_str())
}

/// `report.md`: los números. `peak_ram_mib` viene de `llama-server` si lo lanzó la medición.
pub fn report(label: &str, s: &Summary, peak_ram_mib: Option<f64>) -> String {
    let ms = |p: f64| percentile(&s.block_ms, p) as f64 / 1000.0;
    let avg = |v: &[f64]| {
        if v.is_empty() {
            "-".to_string()
        } else {
            format!("{:.0}", v.iter().sum::<f64>() / v.len() as f64)
        }
    };
    let ratio = if s.words_stored == 0 {
        "-".to_string()
    } else {
        format!("{:.1}x", s.words_in as f64 / s.words_stored as f64)
    };
    format!(
        "# sessions-eval · {label}\n\n\
         | metric | value |\n|---|---|\n\
         | sessions | {} |\n| blocks | {} |\n| blocks with nothing to keep | {} |\n| failed blocks | {} (retries {}) |\n\
         | words in / sent / stored | {} / {} / {} ({ratio}) |\n\
         | topics / notes / lines | {} / {} / {} |\n\
         | `code` not in the conversation | {} / {} |\n\
         | seconds per block p50 / p95 / max | {:.1} / {:.1} / {:.1} |\n\
         | tokens prompt / completion | {} / {} |\n\
         | tokens/s read / write (avg) | {} / {} |\n\
         | peak RAM MiB (llama-server) | {} |\n| Blink | {} |\n\n\
         Topics: `notes.md`. Grading: `grading.csv`. Per block: `blocks.jsonl`.\n",
        s.sessions.len(),
        s.blocks,
        s.ignored_blocks,
        s.failed_blocks,
        s.retries,
        s.words_in,
        s.words_sent,
        s.words_stored,
        s.topics,
        s.notes,
        s.lines,
        s.code_unverified,
        s.code,
        ms(0.5),
        ms(0.95),
        ms(1.0),
        s.prompt_tokens,
        s.completion_tokens,
        avg(&s.prompt_per_second),
        avg(&s.predicted_per_second),
        peak_ram_mib.map_or("-".to_string(), |m| format!("{m:.0}")),
        if s.blink { "yes" } else { "no (lexical only)" },
    )
}

fn percentile(values: &[u64], p: f64) -> u64 {
    if values.is_empty() {
        return 0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    // rango más cercano: el menor valor que deja `p` de los tiempos por debajo o igual
    let idx = ((sorted.len() as f64 * p).ceil() as usize).saturating_sub(1);
    sorted[idx.min(sorted.len() - 1)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::sessions::llm::tests::{completion, fake_server};
    use crate::test_util::TempPath;
    use serde_json::json;
    use std::path::Path;
    use std::time::Duration;

    fn history(home: &Path) {
        let dir = home.join(".claude").join("projects").join("repo");
        std::fs::create_dir_all(&dir).unwrap();
        let lines = [
            json!({"type":"user","cwd":"/repo","timestamp":"2026-12-01T10:00:00Z",
                "message":{"content":"¿SQLite o Postgres para la memoria? mi clave es sk-abcdefghijklmnop1234"}}),
            json!({"type":"assistant","message":{"content":[{"type":"text","text":"Propongo SQLite con WAL."}]}}),
            json!({"type":"user","timestamp":"2026-12-01T10:05:00Z","message":{"content":"Dale, SQLite."}}),
        ];
        let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
        std::fs::write(dir.join("abc123.jsonl"), text).unwrap();
    }

    #[test]
    fn a_measurement_runs_end_to_end_against_a_fake_model() {
        let tmp = TempPath::new("sess-eval");
        let home = tmp.join("home");
        history(&home);
        let reply = "# Base de la memoria\n- Se propusieron `SQLite` y `Redis-Cluster-X`.\n- Se eligió `SQLite`.\n\nTags: sqlite, memoria";
        let (base, seen) = fake_server(vec![completion(reply)]);
        let opts = Options {
            home: home.clone(),
            sessions: vec![],
            project: None,
            last: 10,
            distill: true,
            out: tmp.join("out"),
        };
        let chat = Chat::new(&base, "local", 512, Duration::from_secs(10));
        let summary = evaluate(&opts, &chat, &|_, _| None, |_| {}).unwrap();
        assert_eq!((summary.topics, summary.notes, summary.lines), (1, 1, 2));
        assert_eq!((summary.code_unverified, summary.code), (1, 3));
        assert_eq!(summary.sessions, vec!["abc123"]);
        // sin esquema, ids ni fechas, y con los secretos censurados
        let sent: serde_json::Value = serde_json::from_str(&seen.lock().unwrap()[0]).unwrap();
        let user = sent["messages"][1]["content"].as_str().unwrap();
        assert!(user.starts_with("user: "));
        assert!(user.contains("<hidden key>") && !user.contains("sk-abcdef"));
        let md = std::fs::read_to_string(opts.out.join("notes.md")).unwrap();
        assert!(md.contains("## 01/12/26 10:00 UTC · claude · abc123"));
        assert!(md.contains("not in the conversation: Redis-Cluster-X"));
        let csv = std::fs::read_to_string(opts.out.join("grading.csv")).unwrap();
        assert!(csv.contains("- Se eligió `SQLite`."));
        assert!(report("t", &summary, None).contains("| `code` not in the conversation | 1 / 3 |"));
    }

    #[test]
    fn percentiles_of_block_times() {
        assert_eq!(percentile(&[5, 1, 3], 0.5), 3);
        assert_eq!(percentile(&[5, 1, 3], 1.0), 5);
        assert_eq!(percentile(&[], 0.5), 0);
    }
}
