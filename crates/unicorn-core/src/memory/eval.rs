//! Medición offline de la memoria de archivos (`unicorn admin memory-eval`), sin agentes: se
//! aprende de lo anterior a una fecha de corte y, en cada turno posterior, se mira qué
//! sugeriría la memoria a partir del primer archivo que tocó el agente y si acierta alguno de
//! los que tocó después.
//!
//! Es una aproximación: en el historial no está la búsqueda de Unicorn ni sus `--words`, así
//! que no se aplica la verificación por contenido (la línea real sale menos y acierta igual o
//! más). Solo produce números; los historiales no salen de la PC.
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use anyhow::Result;
use serde::Serialize;

use super::explore::{learn_turn, modified};
use super::history::{self, Turn};
use super::store::{self, Store};
use super::{git, suggest};

/// Resultado de una variante.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Report {
    pub variant: String,
    /// Turnos posteriores al corte con al menos dos archivos tocados.
    pub turns: usize,
    /// Turnos en los que habría salido la línea.
    pub shown: usize,
    /// Líneas con al menos un archivo que el agente tocó después en el turno.
    pub hits: usize,
    /// Aciertos que el agente recién tocó en su 3.ª búsqueda o lectura o más tarde: lo que la
    /// línea le habría ahorrado.
    pub saved: usize,
}

/// Una línea por variante: turnos, cuántas veces salió la línea, aciertos y ahorro.
pub fn render(reports: &[Report], days: u64) -> String {
    let pct = |a: usize, b: usize| {
        if b == 0 {
            0.0
        } else {
            100.0 * a as f64 / b as f64
        }
    };
    let mut out = format!("cutoff: {days} days ago\n");
    for r in reports {
        out.push_str(&format!(
            "{:<5} turns {:>5}  line shown {:>5} ({:>5.1}%)  hits {:>5} ({:>5.1}% of shown)  saved {:>5}\n",
            r.variant,
            r.turns,
            r.shown,
            pct(r.shown, r.turns),
            r.hits,
            pct(r.hits, r.shown),
            r.saved
        ));
    }
    out
}

/// Las tres variantes: solo Git, solo uso y ambas.
pub fn evaluate(home: &Path, cutoff: u64, work: &Path) -> Result<Vec<Report>> {
    let mut train: Vec<(Turn, u64)> = Vec::new();
    let mut test: Vec<Turn> = Vec::new();
    for source in history::discover_for_files(home) {
        let when = modified(source.path());
        let Ok((turns, _)) = history::read(&source, 0) else {
            continue;
        };
        if when < cutoff {
            train.extend(turns.into_iter().map(|t| (t, when)));
        } else {
            test.extend(turns);
        }
    }
    let roots: BTreeSet<PathBuf> = train
        .iter()
        .map(|(t, _)| &t.cwd)
        .chain(test.iter().map(|t| &t.cwd))
        .filter(|cwd| !cwd.as_os_str().is_empty())
        .map(|cwd| crate::stats::project_root(cwd))
        .collect();
    std::fs::create_dir_all(work)?;
    let mut reports = Vec::new();
    for (variant, use_git, use_history) in [
        ("git", true, false),
        ("use", false, true),
        ("both", true, true),
    ] {
        let path = work.join(format!("eval-{variant}.db"));
        let _ = crate::index::remove_db(&path);
        let mut store = Store::open(&path)?;
        if use_history {
            store.write(|c| {
                for (turn, when) in &train {
                    learn_turn(c, turn, *when)?;
                }
                Ok(())
            })?;
        }
        if use_git {
            for root in &roots {
                if let Some((commits, _)) = git::commits(root, None, Some(cutoff))? {
                    let key = crate::stats::key(root);
                    store.write(|c| {
                        for files in &commits {
                            store::add_commit(c, &key, files)?;
                        }
                        Ok(())
                    })?;
                }
            }
        }
        let mut report = score(&store, &test);
        report.variant = variant.to_owned();
        reports.push(report);
        drop(store);
        let _ = crate::index::remove_db(&path);
    }
    Ok(reports)
}

/// Mide una base contra los turnos de prueba.
fn score(store: &Store, test: &[Turn]) -> Report {
    let mut report = Report::default();
    for turn in test {
        let root = crate::stats::project_root(&turn.cwd);
        let key = crate::stats::key(&root);
        let touched = super::explore::touched(turn, &root);
        if touched.len() < 2 {
            continue;
        }
        report.turns += 1;
        let line = suggest::candidates_for_eval(store, &key, &touched[0], &root);
        if line.is_empty() {
            continue;
        }
        report.shown += 1;
        let later = &touched[1..];
        if let Some(i) = later.iter().position(|f| line.contains(f)) {
            report.hits += 1;
            // touched[0] fue el 1.º; el acierto es el (i + 2).º archivo del turno
            if i >= 1 {
                report.saved += 1;
            }
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::TempPath;
    use serde_json::json;

    /// Dos sesiones de Claude que tocan a.rs y b.rs juntos: una vieja (aprende) y una nueva
    /// (prueba).
    #[test]
    fn what_was_learned_before_the_cutoff_predicts_the_next_turn() {
        let tmp = TempPath::new("mem-eval");
        let home = tmp.join("home");
        let root = crate::index::absolute(&tmp.join("repo"));
        std::fs::create_dir_all(root.join(".git")).unwrap();
        for f in ["a.rs", "b.rs", "c.rs"] {
            std::fs::write(root.join(f), "x").unwrap();
        }
        let cwd = root.to_string_lossy().to_string();
        let session = |files: &[&str]| -> String {
            let uses: Vec<_> = files
                .iter()
                .map(|f| json!({"type":"tool_use","name":"Read","input":{"file_path":f}}))
                .collect();
            let lines = [
                json!({"type":"user","cwd":cwd,"message":{"content":"x"}}),
                json!({"type":"assistant","cwd":cwd,"message":{"content":uses}}),
                json!({"type":"user","cwd":cwd,"message":{"content":"y"}}),
                json!({"type":"assistant","cwd":cwd,"message":{"content":uses}}),
            ];
            lines.iter().map(|l| format!("{l}\n")).collect()
        };
        let dir = home.join(".claude/projects/p");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("old.jsonl"), session(&["a.rs", "b.rs"])).unwrap();
        let cutoff = modified(&dir.join("old.jsonl")) + 1;
        std::fs::write(dir.join("new.jsonl"), session(&["a.rs", "c.rs", "b.rs"])).unwrap();
        // la sesión nueva tiene que quedar después del corte
        let later = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(cutoff + 10);
        std::fs::File::options()
            .write(true)
            .open(dir.join("new.jsonl"))
            .unwrap()
            .set_modified(later)
            .unwrap();
        let reports = evaluate(&home, cutoff, &tmp.join("work")).unwrap();
        let used = reports.iter().find(|r| r.variant == "use").unwrap();
        assert_eq!(
            (used.turns, used.shown, used.hits, used.saved),
            (2, 2, 2, 2)
        );
        let git = reports.iter().find(|r| r.variant == "git").unwrap();
        assert_eq!(git.shown, 0);
    }
}
