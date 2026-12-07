mod admin;
mod apis;
mod hook;
mod memory;
mod recall;
mod sessions_eval;
mod settings;
mod stats_view;

use std::io::Write;
use std::process::ExitCode;

use anyhow::Result;
use clap::{Parser, Subcommand};

/// Ayuda de `unicorn --help`: la superficie es la de las herramientas que la IA ya conoce.
const USAGE: &str =
    "Put `unicorn` in front of the usual tools: same syntax, results sorted by relevance.

  unicorn <command> ... [--words \"...\"] [--weight \"...\"]

Commands: rg, grep, git grep, findstr, find, fd, ls, tree, cat, head, tail, sed, Select-String,
Get-ChildItem, Get-Content, web, curl, Invoke-WebRequest (see the skill for details).";

// Estadísticas y mantenimiento; `hook` y los comandos conocidos no pasan por clap.
#[derive(Parser)]
#[command(name = "unicorn", version, before_help = USAGE)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Estadísticas de uso: todos los proyectos, o el de la ruta dada.
    Stats(stats_view::ViewArgs),
    /// Mantenimiento: índice, estado, evaluación y estadísticas (con borrado).
    Admin(admin::AdminArgs),
    /// Lo que se habló en sesiones anteriores del proyecto (memoria de sesiones).
    Recall(recall::RecallArgs),
    /// Memorias de archivos y de sesiones: corridas, estado, listado y borrado (lo usa el Manager).
    #[command(hide = true)]
    Memory(memory::MemoryArgs),
    /// Lo ajustable de `unicorn.toml` con sus rangos, y validación (lo usa el Manager).
    #[command(hide = true)]
    Settings(settings::SettingsArgs),
    /// Modelo y URL de cada API en `apis.toml`, y validación (lo usa el Manager).
    #[command(hide = true)]
    Apis(apis::ApisArgs),
    /// Daemon de embeddings (lo lanza unicorn solo; `--stop` lo cierra).
    #[command(hide = true)]
    Engine {
        #[arg(long)]
        stop: bool,
    },
}

/// `stats`, `admin`, `recall`, `memory`, `settings`, `apis` y `engine` (y la ayuda o la versión) los maneja clap; el
/// resto es un comando conocido.
fn is_own(first: Option<&str>) -> bool {
    matches!(
        first,
        None | Some(
            "stats"
                | "admin"
                | "recall"
                | "engine"
                | "memory"
                | "settings"
                | "apis"
                | "help"
                | "-h"
                | "--help"
                | "-V"
                | "--version"
        )
    )
}

fn run_own() -> Result<()> {
    let cli = Cli::parse(); // errores de uso: clap sale con código 2
    match cli.command {
        Command::Stats(s) => print!("{}", stats_view::view(s)?),
        Command::Admin(a) => print!("{}", admin::run(a)?),
        Command::Recall(r) => print!("{}", recall::run(r)?),
        Command::Memory(m) => print!("{}", memory::run(m)?),
        Command::Settings(a) => print!("{}", settings::run(a)?),
        Command::Apis(a) => print!("{}", apis::run(a)?),
        Command::Engine { stop: true } => {
            unicorn_core::neural::stop_daemon();
        }
        Command::Engine { stop: false } => unicorn_core::neural::run_daemon()?,
    }
    Ok(())
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    // lo llama el agente: sin clap (un error de uso saldría con 2, que bloquea la herramienta)
    if argv.first().is_some_and(|a| a == "hook") {
        hook::main(&argv[1..]);
        return ExitCode::SUCCESS;
    }
    let result = if is_own(argv.first().map(String::as_str)) {
        run_own()
    } else {
        unicorn_core::run::execute_measured(&argv).map(|(out, sample)| {
            // primero la respuesta; las estadísticas después, fuera del camino de la IA
            print!("{out}");
            let _ = std::io::stdout().flush();
            unicorn_core::stats::record(&sample);
            if let Ok(cwd) = std::env::current_dir() {
                unicorn_core::memory::record(&sample, &cwd);
            }
        })
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn usage_names_every_command() {
        for name in unicorn_core::run::COMMANDS {
            assert!(super::USAGE.contains(name), "falta {name} en USAGE");
        }
    }
}
