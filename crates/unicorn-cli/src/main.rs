mod admin;
mod mcp;
mod stats_view;

use std::io::Write;
use std::process::ExitCode;

use anyhow::Result;
use clap::{Parser, Subcommand};

/// Ayuda de `unicorn --help`: la superficie es la de las herramientas que la IA ya conoce.
const USAGE: &str =
    "Put `unicorn` in front of the usual tools: same syntax, results sorted by relevance.

  unicorn <command> ... [--words \"...\"] [--weight \"...\"]

Commands: rg, grep, find, ls, cat, head, tail, sed, Select-String, Get-ChildItem, Get-Content,
web, curl, Invoke-WebRequest (see the skill for details).";

// Mantenimiento y servidor MCP; los comandos conocidos no pasan por clap.
#[derive(Parser)]
#[command(name = "unicorn", version, before_help = USAGE)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Mantenimiento: índice, estado y evaluación.
    Admin(admin::AdminArgs),
    /// Servidor MCP por stdio, con una sola herramienta `unicorn`.
    Mcp,
}

/// `admin` y `mcp` (y la ayuda o la versión) los maneja clap; el resto es un comando conocido.
fn is_own(first: Option<&str>) -> bool {
    matches!(
        first,
        None | Some("admin" | "mcp" | "help" | "-h" | "--help" | "-V" | "--version")
    )
}

fn run_own() -> Result<()> {
    let cli = Cli::parse(); // errores de uso: clap sale con código 2
    match cli.command {
        Command::Admin(a) => print!("{}", admin::run(a)?),
        Command::Mcp => mcp::serve()?,
    }
    Ok(())
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let result = if is_own(argv.first().map(String::as_str)) {
        run_own()
    } else {
        unicorn_core::run::execute_measured(&argv).map(|(out, sample)| {
            // primero la respuesta; las estadísticas después, fuera del camino de la IA
            print!("{out}");
            let _ = std::io::stdout().flush();
            unicorn_core::stats::record(&sample);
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
