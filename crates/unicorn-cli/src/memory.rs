//! `unicorn memory …` (oculto): las memorias de archivos y de sesiones para el Manager y la
//! tarea programada. Responde en JSON; el Manager nunca abre una base, así el formato es solo
//! de `unicorn-core`.
use std::cell::RefCell;
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use clap::Subcommand;
use serde_json::json;
use unicorn_core::memory::sessions::{
    self, calibrate, cloud, duplicates, edit, run as sessions_run, topics,
};
use unicorn_core::memory::{self, explore, store};
use unicorn_core::sources::{self, default_store};

#[derive(clap::Args)]
pub struct MemoryArgs {
    #[command(subcommand)]
    command: MemoryCommand,
}

#[derive(Subcommand)]
enum MemoryCommand {
    /// Lee historiales y Git, aprende relaciones y limpia lo que ya no existe (lenta).
    Explore,
    /// Proyectos, tamaño, tope y exploración en curso.
    Status,
    /// Archivos de un proyecto con sus relaciones, filtrados y por páginas.
    List {
        #[arg(long)]
        project: String,
        #[arg(long, default_value = "")]
        filter: String,
        #[arg(long, default_value_t = 0)]
        offset: usize,
        #[arg(long, default_value_t = 50)]
        limit: usize,
    },
    /// Borra uno o varios proyectos, un archivo con sus relaciones, una relación, o todo (`--all`).
    Forget {
        #[arg(long, required_unless_present = "all")]
        project: Vec<String>,
        #[arg(long, conflicts_with = "pair")]
        file: Option<String>,
        #[arg(long, num_args = 2, value_names = ["A", "B"])]
        pair: Option<Vec<String>>,
        #[arg(long, conflicts_with_all = ["project", "file", "pair"])]
        all: bool,
    },
    /// Excluye proyectos (borra lo aprendido y no aprende más) o los vuelve a incluir.
    Exclude {
        #[arg(long, required = true)]
        project: Vec<String>,
        #[arg(long)]
        undo: bool,
    },
    /// Una corrida de la memoria de sesiones (la lanza la tarea programada).
    Sessions,
    /// Memoria de sesiones: activada, qué falta, proyectos, tamaño y última corrida.
    SessionsStatus,
    /// Temas de un proyecto, filtrados por título o tags y por páginas.
    SessionsList {
        #[arg(long)]
        project: String,
        #[arg(long, default_value = "")]
        filter: String,
        #[arg(long, default_value_t = 0)]
        offset: usize,
        #[arg(long, default_value_t = 50)]
        limit: usize,
    },
    /// Un tema con sus notas y líneas.
    SessionsTopic {
        #[arg(long)]
        id: i64,
    },
    /// Borra una nota, un tema, lo de uno o varios proyectos, o todo (`--all`).
    SessionsForget {
        #[arg(long, conflicts_with_all = ["topic", "note", "all"])]
        project: Vec<String>,
        #[arg(long, conflicts_with_all = ["note", "all"])]
        topic: Option<i64>,
        #[arg(long, conflicts_with = "all")]
        note: Option<i64>,
        #[arg(long)]
        all: bool,
    },
    /// Corrige el título de un tema o las líneas de una nota (`--lines`: JSON
    /// `[{"id": …, "text": …}]`; un texto vacío borra la línea).
    SessionsEdit {
        #[arg(long, conflicts_with_all = ["note", "lines"], requires = "title")]
        topic: Option<i64>,
        #[arg(long, conflicts_with_all = ["note", "lines"])]
        title: Option<String>,
        #[arg(long, requires = "lines")]
        note: Option<i64>,
        #[arg(long)]
        lines: Option<String>,
    },
    /// Busca líneas repetidas en las notas guardadas, sin cambiar nada.
    SessionsDuplicates,
    /// Combina los grupos elegidos de `sessions-duplicates`, por su huella.
    SessionsCombine {
        #[arg(long, required = true, num_args = 1.., value_name = "FINGERPRINT")]
        groups: Vec<String>,
    },
    /// Excluye proyectos de la memoria de sesiones o los vuelve a incluir.
    SessionsExclude {
        #[arg(long, required = true)]
        project: Vec<String>,
        #[arg(long)]
        undo: bool,
    },
    /// Proveedores cloud de la memoria de sesiones: orden, modelo, qué les falta y sus pausas.
    SessionsCloud,
    /// Un pedido real con un texto fijo a un proveedor cloud, con la clave del almacén seguro.
    SessionsCloudTest {
        #[arg(long)]
        provider: String,
    },
    /// Levanta la pausa de un proveedor cloud.
    SessionsCloudResume {
        #[arg(long)]
        provider: String,
    },
    /// Prueba configuraciones de `llama-server` y devuelve la más rápida que anda (lenta).
    SessionsCalibrate {
        #[arg(long)]
        server: std::path::PathBuf,
        #[arg(long)]
        model: std::path::PathBuf,
    },
}

pub fn run(args: MemoryArgs) -> Result<String> {
    let dir = memory::dir().context("no user folder for Unicorn")?;
    let out = match args.command {
        MemoryCommand::Sessions => serde_json::to_value(run_sessions(&dir)?)?,
        MemoryCommand::SessionsStatus => {
            serde_json::to_value(sessions_run::status(&dir, &sessions_config())?)?
        }
        MemoryCommand::SessionsList {
            project,
            filter,
            offset,
            limit,
        } => match open_sessions_read(&dir) {
            Some(s) => serde_json::to_value(sessions::store::list(
                s.conn(),
                &project,
                &filter,
                offset,
                limit,
            )?)?,
            None => json!({"total": 0, "topics": []}),
        },
        MemoryCommand::SessionsTopic { id } => match open_sessions_read(&dir) {
            Some(s) => serde_json::to_value(topics::view(s.conn(), id)?)?,
            None => serde_json::Value::Null,
        },
        MemoryCommand::SessionsForget {
            project,
            topic,
            note,
            all,
        } => {
            not_while_processing(&dir)?;
            if all {
                sessions_run::forget_all(&dir);
                json!({"forgotten": true})
            } else {
                let Some(mut s) = open_sessions_write(&dir)? else {
                    return Ok(json!({"forgotten": false}).to_string());
                };
                let done = s.write(|c| match (topic, note) {
                    (Some(t), _) => sessions::store::forget_topic(c, t),
                    (_, Some(n)) => sessions::store::forget_note(c, n),
                    _ => any_forgotten(&project, |p| sessions::store::forget_project(c, p)),
                })?;
                json!({"forgotten": done})
            }
        }
        MemoryCommand::SessionsEdit {
            topic,
            title,
            note,
            lines,
        } => {
            not_while_processing(&dir)?;
            let Some(mut s) = open_sessions_write(&dir)? else {
                return Ok(json!({"edited": false}).to_string());
            };
            let edited = match (topic, title, note, lines) {
                (Some(t), Some(title), _, _) => s.write(|c| edit::rename_topic(c, t, &title))?,
                (_, _, Some(n), Some(lines)) => {
                    let edits: Vec<edit::LineEdit> =
                        serde_json::from_str(&lines).context("--lines must be a JSON list")?;
                    s.write(|c| edit::edit_note(c, n, &edits, &embed_text))?
                }
                _ => bail!("give --topic with --title, or --note with --lines"),
            };
            json!({"edited": edited})
        }
        // sin el lock de la corrida: el Manager tomaría el análisis por una y «Cancelar» lo mataría
        MemoryCommand::SessionsDuplicates => {
            let analysis = match read_sessions(&dir)? {
                Some(s) => duplicates::analyze(s.conn())?,
                None => duplicates::Analysis::default(),
            };
            serde_json::to_value(analysis)?
        }
        MemoryCommand::SessionsCombine { groups } => {
            not_while_processing(&dir)?;
            // primero se lee: abrir para escribir descartaría una base de otra versión
            read_sessions(&dir)?.context("there is no session memory")?;
            let mut s = sessions::store::Store::open(&dir.join(sessions_run::DB))?;
            json!({"removed": s.write(|c| duplicates::combine(c, &groups))?})
        }
        MemoryCommand::SessionsExclude { project, undo } => {
            not_while_processing(&dir)?;
            let mut s = sessions::store::Store::open(&dir.join(sessions_run::DB))?;
            s.write(|c| {
                project
                    .iter()
                    .try_for_each(|p| sessions::store::set_excluded(c, p, !undo))
            })?;
            json!({"excluded": !undo})
        }
        MemoryCommand::SessionsCloud => {
            let cfg = config().sessions_cloud;
            let rows = cloud::status(
                &cfg,
                default_store().as_ref(),
                &sources::Store::open_default()?,
            );
            json!({"enabled": cfg.enabled, "providers": rows})
        }
        MemoryCommand::SessionsCloudTest { provider } => check_cloud(&provider)?,
        MemoryCommand::SessionsCloudResume { provider } => {
            cloud::resume(&provider, &sources::Store::open_default()?)?;
            json!({"resumed": true})
        }
        MemoryCommand::SessionsCalibrate { server, model } => serde_json::to_value(
            calibrate::calibrate(&server, &model, &calibrate::log_dir(&dir))?,
        )?,
        MemoryCommand::Explore => {
            let summary = explore::explore(
                &dir,
                &unicorn_core::index::os_home().context("no home folder")?,
                budget_mb(),
            )?;
            serde_json::to_value(summary)?
        }
        MemoryCommand::Status => status(&dir)?,
        MemoryCommand::List {
            project,
            filter,
            offset,
            limit,
        } => match open(&dir)? {
            Some(s) => {
                serde_json::to_value(store::list(s.conn(), &project, &filter, offset, limit)?)?
            }
            None => json!({"total": 0, "files": []}),
        },
        MemoryCommand::Forget {
            project,
            file,
            pair,
            all,
        } => {
            not_while_exploring(&dir)?;
            if all {
                memory::forget_all(&dir);
                json!({"forgotten": true})
            } else {
                let Some(mut s) = open(&dir)? else {
                    return Ok(json!({"forgotten": false}).to_string());
                };
                let done = s.write(|c| match (&file, &pair, &project[..]) {
                    (None, None, projects) => {
                        any_forgotten(projects, |p| store::forget_project(c, p))
                    }
                    (Some(f), _, [project]) => store::forget_file(c, project, f),
                    (_, Some(p), [project]) => store::forget_pair(c, project, &p[0], &p[1]),
                    _ => bail!("--file and --pair take a single --project"),
                })?;
                json!({"forgotten": done})
            }
        }
        MemoryCommand::Exclude { project, undo } => {
            not_while_exploring(&dir)?;
            let mut s = store::Store::open(&memory::db_path(&dir))?;
            s.write(|c| {
                project
                    .iter()
                    .try_for_each(|p| store::set_excluded(c, p, !undo))
            })?;
            json!({"excluded": !undo})
        }
    };
    Ok(format!("{out}\n"))
}

/// Borra cada proyecto y dice si había algo que borrar en alguno. Va dentro de una sola
/// escritura: si uno falla, no se borra ninguno.
fn any_forgotten(projects: &[String], forget: impl Fn(&str) -> Result<bool>) -> Result<bool> {
    projects
        .iter()
        .try_fold(false, |any, project| Ok(forget(project)? || any))
}

fn status(dir: &Path) -> Result<serde_json::Value> {
    let (projects, size) = match open(dir)? {
        Some(s) => (store::projects(s.conn())?, store::size_bytes(s.conn())?),
        None => (vec![], 0),
    };
    Ok(json!({
        "projects": projects,
        "size_bytes": size,
        "budget_mb": budget_mb(),
        "running": explore::running(dir),
        "progress": explore::progress(dir),
    }))
}

/// La base si existe (sin crearla).
fn open(dir: &Path) -> Result<Option<store::Store>> {
    let path = memory::db_path(dir);
    if !path.is_file() {
        return Ok(None);
    }
    Ok(Some(store::Store::open(&path)?))
}

fn not_while_exploring(dir: &Path) -> Result<()> {
    if let Some(pid) = explore::running(dir) {
        bail!("an exploration is running (pid {pid}); cancel it first");
    }
    Ok(())
}

/// Una corrida con lo real: Blink, `llama-server`, la hora, la RAM, la alimentación y la
/// inactividad del sistema.
fn run_sessions(dir: &Path) -> Result<sessions_run::Summary> {
    use unicorn_core::memory::sessions::pace::Signals;
    use unicorn_core::system;
    let home = unicorn_core::index::os_home().context("no home folder")?;
    let started = std::time::Instant::now();
    let clock = || started.elapsed();
    let signals = || Signals {
        idle: system::idle_seconds(),
        power: system::power(),
    };
    let config = config();
    // apagados, ni se leen las claves ni se abre la base de las fuentes
    let chain = if config.sessions.enabled && config.sessions_cloud.enabled {
        Some(RefCell::new(cloud::Chain::new(
            &config.sessions_cloud,
            &sources::Client::new(sources_store()?),
            default_store().as_ref(),
            &clock,
            &std::thread::sleep,
        )))
    } else {
        None
    };
    let ask = |system: &str, user: &str| chain.as_ref()?.borrow_mut().ask(system, user);
    let deps = sessions_run::Deps {
        home: &home,
        env: &sessions_run::real_env,
        embed: &embed_text,
        cloud: chain.is_some().then_some(&ask),
        start: &sessions_run::start_llama,
        save_args: &unicorn_core::config::save_sessions_args,
        now: unicorn_core::walk::unix_now(),
        clock: &clock,
        free_ram: &system::free_ram,
        signals: &signals,
    };
    sessions_run::run(dir, &config.sessions, &deps)
}

/// `sources.db`, donde quedan las pausas de los proveedores.
fn sources_store() -> Result<Arc<sources::Store>> {
    Ok(Arc::new(sources::Store::open_default()?))
}

/// Cómo le fue a la prueba de `provider`: si anduvo, cuánto tardó y, si no, por qué.
fn check_cloud(provider: &str) -> Result<serde_json::Value> {
    let client = sources::Client::new(sources_store()?);
    let started = std::time::Instant::now();
    let cfg = config().sessions_cloud;
    let result = cloud::check(provider, &cfg, &client, default_store().as_ref())?;
    Ok(json!({
        "ok": result.is_ok(),
        "ms": started.elapsed().as_millis() as u64,
        "failure": result.err().map_or("", |f| f.code()),
    }))
}

/// Blink multilingüe: el que usan la corrida y las correcciones de la memoria de sesiones.
fn embed_text(query: &str, texts: &[String]) -> Option<unicorn_core::neural::Embedded> {
    unicorn_core::neural::embed(unicorn_core::neural::Model::Text, query, texts)
}

/// Abre la base de sesiones en solo lectura: nunca la crea, modifica ni descarta si es de otra versión.
fn open_sessions_read(dir: &Path) -> Option<sessions::store::Store> {
    read_sessions(dir).ok().flatten()
}

/// Como [`open_sessions_read`], pero informa por qué no se pudo leer.
fn read_sessions(dir: &Path) -> Result<Option<sessions::store::Store>> {
    sessions::store::Store::open_read(
        &dir.join(sessions_run::DB),
        std::time::Duration::from_secs(2),
    )
}

/// Abre la base de sesiones para una escritura explícita si ya existe en disco.
fn open_sessions_write(dir: &Path) -> Result<Option<sessions::store::Store>> {
    let path = dir.join(sessions_run::DB);
    if !path.is_file() {
        return Ok(None);
    }
    Ok(Some(sessions::store::Store::open(&path)?))
}

fn not_while_processing(dir: &Path) -> Result<()> {
    if let Some(pid) = sessions_run::running(dir) {
        bail!("a session memory run is in progress (pid {pid}); wait or cancel it first");
    }
    Ok(())
}

/// `[sessions]` del usuario.
pub fn sessions_config() -> unicorn_core::config::Sessions {
    config().sessions
}

fn config() -> unicorn_core::config::Config {
    std::env::current_dir()
        .ok()
        .and_then(|cwd| unicorn_core::config::Config::load(&cwd).ok())
        .unwrap_or_default()
}

/// Tope de la configuración del usuario.
fn budget_mb() -> u64 {
    unicorn_core::index::user_dir()
        .and_then(|d| unicorn_core::config::Config::load(&d).ok())
        .unwrap_or_default()
        .memory
        .relations_mb
}
