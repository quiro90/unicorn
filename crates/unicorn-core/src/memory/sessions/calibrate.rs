//! Calibración de `llama-server` (la pide el Manager al instalar y con «calibrar de nuevo»):
//! prueba configuraciones de la más rápida a la más segura con una entrada del tamaño de un
//! bloque y se queda con la más rápida que termina. No se puede deducir de antemano: en la
//! calibración del paso 00, Vulkan sobre una placa integrada se caía (`ErrorDeviceLost`) con el
//! lote por defecto y andaba con lotes chicos.
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::Result;
use serde::Serialize;

use super::llm::Chat;
use super::server::{Launch, Server};

/// Configuraciones a probar, en orden. Con GPU: todas las capas y lotes cada vez más chicos,
/// sin flash attention (en una placa integrada leía más lento). Al final, solo procesador.
pub const LADDER: [&[&str]; 4] = [
    &["-ngl", "99", "-ub", "256", "-fa", "off"],
    &["-ngl", "99", "-ub", "128", "-fa", "off"],
    &["-ngl", "99", "-ub", "64", "-fa", "off"],
    &["-ngl", "0"],
];
/// El escalón que sigue a `args` en la escalera; `None` si `args` no es un escalón (flags
/// elegidos a mano) o ya es el último.
pub fn below(args: &[String]) -> Option<Vec<String>> {
    let i = LADDER.iter().position(|rung| rung.iter().eq(args.iter()))?;
    LADDER
        .get(i + 1)
        .map(|rung| rung.iter().map(|a| a.to_string()).collect())
}

/// Palabras de la entrada de prueba: lo que suele recibir el modelo por bloque, ya acortado.
const PROBE_WORDS: usize = 3_000;
/// Tokens que escribe la prueba: alcanza para medir la escritura.
const PROBE_TOKENS: usize = 64;
const CONTEXT: usize = 16_384;
/// Tokens que lee y escribe el modelo en un bloque típico, para comparar configuraciones. El
/// Manager estima con los mismos cuánto tarda un bloque.
const BLOCK_IN: f64 = 6_000.0;
const BLOCK_OUT: f64 = 450.0;

/// Cómo le fue a una configuración.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Trial {
    pub args: Vec<String>,
    pub ok: bool,
    /// Tokens por segundo leyendo y escribiendo.
    pub read: Option<f64>,
    pub write: Option<f64>,
    pub seconds: f64,
    pub error: Option<String>,
}

/// El resultado: cada prueba y los flags elegidos (`None` si ninguna anduvo).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Calibration {
    pub trials: Vec<Trial>,
    pub chosen: Option<Vec<String>>,
}

/// Prueba la escalera con `server` y `model`. `log_dir` guarda la salida de cada prueba.
pub fn calibrate(server: &Path, model: &Path, log_dir: &Path) -> Result<Calibration> {
    std::fs::create_dir_all(log_dir)?;
    let probe = probe_text();
    let mut trials = Vec::new();
    for (i, args) in LADDER.iter().enumerate() {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        let launch = Launch {
            binary: server.to_path_buf(),
            model: model.to_path_buf(),
            context: CONTEXT,
            threads: None,
            extra: args.clone(),
            log: log_dir.join(format!("calibrate-{i}.log")),
        };
        trials.push(trial(&launch, &probe));
    }
    Ok(choose(trials))
}

/// La más rápida de las que anduvieron: lo que más pesa en un bloque es escribir, después leer.
pub fn choose(trials: Vec<Trial>) -> Calibration {
    let speed = |t: &Trial| {
        BLOCK_OUT / t.write.unwrap_or(1.0).max(0.1) + BLOCK_IN / t.read.unwrap_or(1.0).max(0.1)
    };
    let chosen = trials
        .iter()
        .filter(|t| t.ok)
        .min_by(|a, b| speed(a).total_cmp(&speed(b)))
        .map(|t| t.args.clone());
    Calibration { trials, chosen }
}

fn trial(launch: &Launch, probe: &str) -> Trial {
    let started = std::time::Instant::now();
    let mut out = Trial {
        args: launch.extra.clone(),
        ok: false,
        read: None,
        write: None,
        seconds: 0.0,
        error: None,
    };
    let result = Server::start(launch).and_then(|mut server| {
        let chat = Chat::new(
            &server.base,
            "local",
            PROBE_TOKENS,
            Duration::from_secs(600),
        );
        let reply = chat.ask("Summarize the text in one line.", probe)?;
        // una caída de la GPU a veces llega después de responder
        if !server.alive() {
            anyhow::bail!("llama-server stopped after answering");
        }
        Ok(reply)
    });
    match result {
        Ok(reply) => {
            out.ok = true;
            out.read = reply.prompt_per_second;
            out.write = reply.predicted_per_second;
        }
        Err(e) => out.error = Some(format!("{e:#}").lines().next().unwrap_or("").to_owned()),
    }
    out.seconds = started.elapsed().as_secs_f64();
    out
}

/// Una conversación de prueba del tamaño de un bloque acortado.
fn probe_text() -> String {
    let exchange = "user: ¿Conviene guardar la memoria en SQLite o en archivos sueltos? \
        Quiero algo que no se corrompa si se corta la luz.\n\nai: SQLite con WAL aguanta cortes: \
        cada transacción queda entera o no queda. Con archivos sueltos habría que reescribir \
        con renombrado atómico y aun así se pierde el orden entre archivos. Propongo SQLite.\n\n";
    let words = exchange.split_whitespace().count();
    exchange.repeat(PROBE_WORDS / words + 1)
}

/// Dónde guardar los registros de la calibración.
pub fn log_dir(memory_dir: &Path) -> PathBuf {
    memory_dir.join("calibrate")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trial(args: &[&str], ok: bool, read: f64, write: f64) -> Trial {
        Trial {
            args: args.iter().map(|a| a.to_string()).collect(),
            ok,
            read: Some(read),
            write: Some(write),
            seconds: 1.0,
            error: None,
        }
    }

    #[test]
    fn the_fastest_working_configuration_wins() {
        let c = choose(vec![
            trial(&["-ub", "256"], false, 500.0, 7.0),
            trial(&["-ub", "64"], true, 110.0, 3.0),
            trial(&["-ngl", "0"], true, 46.0, 4.3),
        ]);
        // 64: 150 + 55 s; CPU: 105 + 130 s
        assert_eq!(c.chosen, Some(vec!["-ub".to_string(), "64".to_string()]));
        assert!(
            choose(vec![trial(&["x"], false, 1.0, 1.0)])
                .chosen
                .is_none()
        );
    }

    #[test]
    fn an_unmeasured_working_configuration_still_counts() {
        let unmeasured = Trial {
            read: None,
            ..trial(&["x"], true, 0.0, 5.0)
        };
        let failed = trial(&["y"], false, 500.0, 50.0);
        let c = choose(vec![failed, unmeasured]);
        assert_eq!(c.chosen, Some(vec!["x".to_string()]));
    }

    /// El mismo archivo lo comprueba el Manager (`installer/backend/contract_test.go`).
    #[test]
    fn the_typical_block_matches_the_manager() {
        let contract: serde_json::Value =
            serde_json::from_str(include_str!("../../../../../tests/contracts/sessions.json"))
                .unwrap();
        let tokens = &contract["block_tokens"];
        assert_eq!(tokens["read"].as_f64(), Some(BLOCK_IN));
        assert_eq!(tokens["write"].as_f64(), Some(BLOCK_OUT));
    }

    #[test]
    fn below_follows_the_ladder_and_leaves_custom_flags_alone() {
        let owned = |r: &[&str]| r.iter().map(|a| a.to_string()).collect::<Vec<_>>();
        assert_eq!(below(&owned(LADDER[0])), Some(owned(LADDER[1])));
        assert_eq!(below(&owned(LADDER[2])), Some(owned(LADDER[3])));
        assert_eq!(below(&owned(LADDER[3])), None);
        assert_eq!(below(&owned(&["-ngl", "20"])), None);
        assert_eq!(below(&[]), None);
    }

    #[test]
    fn a_missing_server_fails_every_step_without_panicking() {
        let dir = std::env::temp_dir().join(format!("unicorn-calib-{}", std::process::id()));
        let c = calibrate(Path::new("no-such-server"), Path::new("no.gguf"), &dir).unwrap();
        assert_eq!(c.trials.len(), LADDER.len());
        assert!(c.trials.iter().all(|t| !t.ok && t.error.is_some()));
        assert!(c.chosen.is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_probe_is_the_size_of_a_shortened_block() {
        let words = probe_text().split_whitespace().count();
        assert!((PROBE_WORDS..PROBE_WORDS + 100).contains(&words));
    }
}
