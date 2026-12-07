//! Exploración (`unicorn memory explore`): lee los historiales de los agentes y Git, aprende
//! relaciones y limpia lo que ya no existe. Es lenta a propósito y corre aparte: la lanza el
//! Manager, desprendida y con prioridad baja, y avisa su avance en `explore.json`.
//!
//! Una sola a la vez (`explore.lock` con el PID). Guarda en lotes cortos: si se corta, lo
//! guardado queda completo y la próxima retoma desde los offsets y commits anotados.
use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

use super::history::{self, Step, Turn};
use super::store::{self, Store};
use super::{events, git};

const LOCK: &str = "explore.lock";
const PROGRESS: &str = "explore.json";
/// Commits por transacción: corta, para no frenar a otro escritor.
const COMMITS_PER_BATCH: usize = 500;

/// Fase en curso, en el orden en que corren.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Agents,
    Projects,
    Git,
    Cleanup,
    Saving,
    Done,
    Failed,
}

/// Lo que lee el Manager para mostrar el avance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Progress {
    pub pid: u32,
    pub phase: Phase,
    /// Elemento actual (historial o proyecto) y cuántos van de cuántos.
    pub current: String,
    pub done: usize,
    pub total: usize,
    pub started: u64,
    pub finished: u64,
    /// Avisos que no cortan (por ejemplo, sin `git`).
    pub notes: Vec<String>,
    pub error: Option<String>,
}

/// Resultado de una exploración.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Summary {
    pub sources: usize,
    pub turns: usize,
    pub projects: usize,
    pub commits: usize,
    pub pruned: usize,
}

/// PID de la exploración en curso, si hay una viva.
pub fn running(dir: &Path) -> Option<u32> {
    holder(&dir.join(LOCK))
}

/// PID vivo que tiene el lock `path`.
pub(super) fn holder(path: &Path) -> Option<u32> {
    let pid: u32 = std::fs::read_to_string(path).ok()?.trim().parse().ok()?;
    alive(pid).then_some(pid)
}

/// Lee el avance de la última exploración.
pub fn progress(dir: &Path) -> Option<Progress> {
    serde_json::from_str(&std::fs::read_to_string(dir.join(PROGRESS)).ok()?).ok()
}

/// Explora los historiales de `home` y los repos de los proyectos encontrados (y los ya
/// guardados). Falla si ya hay otra exploración en curso.
pub fn explore(dir: &Path, home: &Path, budget_mb: u64) -> Result<Summary> {
    std::fs::create_dir_all(dir)?;
    let _lock = Lock::take(&dir.join(LOCK), "an exploration")?;
    let mut report = Report::new(dir);
    let result = run(dir, home, budget_mb, &mut report);
    match &result {
        Ok(_) => report.finish(Phase::Done, None),
        Err(e) => report.finish(Phase::Failed, Some(e.to_string())),
    }
    result
}

fn run(dir: &Path, home: &Path, budget_mb: u64, report: &mut Report) -> Result<Summary> {
    let mut store = Store::open(&super::db_path(dir))?;
    events::integrate(&mut store, &super::events_path(dir))?;
    let mut summary = Summary::default();

    let mut roots = learn_agents(&mut store, home, report, &mut summary)?;

    // proyectos: los encontrados más los que ya estaban
    report.phase(Phase::Projects, 0);
    for root in store::roots(store.conn())? {
        roots.insert(PathBuf::from(root));
    }
    let roots: Vec<PathBuf> = roots.into_iter().collect();
    summary.projects = roots.len();

    learn_git(&mut store, &roots, report, &mut summary)?;
    cleanup(&mut store, &roots, report, &mut summary)?;

    report.phase(Phase::Saving, 0);
    store.write(store::drop_empty_projects)?;
    store::enforce_budget(&mut store, budget_mb * 1024 * 1024)?;
    Ok(summary)
}

/// Agentes: turnos nuevos de cada historial, por proyecto. Devuelve las raíces encontradas.
fn learn_agents(
    store: &mut Store,
    home: &Path,
    report: &mut Report,
    summary: &mut Summary,
) -> Result<BTreeSet<PathBuf>> {
    let sources = history::discover_for_files(home);
    report.phase(Phase::Agents, sources.len());
    let mut roots: BTreeSet<PathBuf> = BTreeSet::new();
    for (i, source) in sources.iter().enumerate() {
        report.step(&source.path.to_string_lossy(), i);
        let key = source.path.to_string_lossy().to_string();
        let head = history::head_hash(&source.path);
        let offset = match store::source(store.conn(), &key)? {
            Some((offset, hash)) if hash == head => offset,
            _ => 0,
        };
        let Ok((turns, new_offset)) = history::read(source, offset) else {
            continue;
        };
        let when = modified(&source.path);
        store.write(|c| {
            for turn in &turns {
                if let Some(root) = learn_turn(c, turn, when)? {
                    roots.insert(root);
                }
            }
            store::set_source(c, &key, new_offset, head)
        })?;
        summary.sources += 1;
        summary.turns += turns.len();
    }
    Ok(roots)
}

/// Git: commits nuevos de cada proyecto con repositorio.
fn learn_git(
    store: &mut Store,
    roots: &[PathBuf],
    report: &mut Report,
    summary: &mut Summary,
) -> Result<()> {
    report.phase(Phase::Git, roots.len());
    let mut git_missing = false;
    for (i, root) in roots.iter().enumerate() {
        report.step(&root.to_string_lossy(), i);
        let key = crate::stats::key(root);
        if !root.join(".git").exists() || store::is_excluded(store.conn(), &key)? {
            continue;
        }
        let since = store::last_commit(store.conn(), &key)?;
        let Some((commits, head)) = git::commits(root, since.as_deref(), None)? else {
            git_missing = true;
            continue;
        };
        for batch in commits.chunks(COMMITS_PER_BATCH) {
            store.write(|c| {
                for files in batch {
                    store::add_commit(c, &key, files)?;
                }
                Ok(())
            })?;
        }
        summary.commits += commits.len();
        store.write(|c| store::set_last_commit(c, &key, &head))?;
    }
    if git_missing {
        report.note("git not found or a repository could not be read");
    }
    Ok(())
}

/// Limpieza: archivos y proyectos que ya no existen.
fn cleanup(
    store: &mut Store,
    roots: &[PathBuf],
    report: &mut Report,
    summary: &mut Summary,
) -> Result<()> {
    report.phase(Phase::Cleanup, roots.len());
    let now = crate::walk::unix_now();
    for (i, root) in roots.iter().enumerate() {
        report.step(&root.to_string_lossy(), i);
        let key = crate::stats::key(root);
        summary.pruned += store.write(|c| {
            let pruned = store::prune_missing(c, &key)?;
            if root.is_dir() && !store::is_excluded(c, &key)? {
                store::set_explored(c, &key, now)?;
            }
            Ok(pruned)
        })?;
    }
    Ok(())
}

/// Aprende de un turno: los archivos tocados juntos y en qué terminó cada búsqueda. Devuelve
/// la raíz del proyecto, si el turno tenía una.
pub(super) fn learn_turn(
    c: &rusqlite::Connection,
    turn: &Turn,
    when: u64,
) -> Result<Option<PathBuf>> {
    if turn.cwd.as_os_str().is_empty() {
        return Ok(None);
    }
    let root = crate::stats::project_root(&turn.cwd);
    let key = crate::stats::key(&root);
    let rel = |p: &PathBuf| super::relative(&root, p);
    let touched = touched(turn, &root);
    if touched.is_empty() {
        return Ok(None);
    }
    if (2..=store::MAX_FILES_TOGETHER).contains(&touched.len()) {
        store::add_use(c, &key, &touched, when)?;
    }
    // una búsqueda termina en el primer archivo que se tocó después
    for (i, step) in turn.steps.iter().enumerate() {
        let Step::Search(fp) = step else {
            continue;
        };
        let next = turn.steps[i + 1..].iter().find_map(|s| match s {
            Step::Touch(p) => rel(p),
            Step::Search(_) => None,
        });
        if let Some(file) = next {
            store::add_query(c, &key, fp, &file, when)?;
        }
    }
    Ok(Some(root))
}

/// Archivos que tocó un turno, relativos a `root` y sin repetir, en orden.
pub(super) fn touched(turn: &Turn, root: &Path) -> Vec<String> {
    let mut touched: Vec<String> = Vec::new();
    for step in &turn.steps {
        if let Step::Touch(p) = step
            && let Some(r) = super::relative(root, p).filter(|r| !touched.contains(r))
        {
            touched.push(r);
        }
    }
    touched
}

/// Fecha de modificación de un archivo (segundos); el "cuándo" de un historial.
pub(super) fn modified(path: &Path) -> u64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

// ---- bloqueo y avance ----

/// Un archivo con el PID mientras dura un proceso largo de la memoria (`explore.lock`,
/// `sessions.lock`); se borra al terminar, también si falla.
pub(super) struct Lock(PathBuf);

impl Lock {
    /// `what` nombra el proceso en el error («an exploration»).
    pub(super) fn take(path: &Path, what: &str) -> Result<Self> {
        if let Some(pid) = holder(path) {
            bail!("{what} is already running (pid {pid})");
        }
        let path = path.to_path_buf();
        // un PID muerto se reemplaza; dos que arrancan a la vez: gana el que crea el archivo
        let _ = std::fs::remove_file(&path);
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        write!(file, "{}", std::process::id())?;
        Ok(Self(path))
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Escribe `explore.json` (temporal + renombrado: el Manager nunca lee uno a medias).
struct Report {
    path: PathBuf,
    progress: Progress,
}

impl Report {
    fn new(dir: &Path) -> Self {
        let report = Self {
            path: dir.join(PROGRESS),
            progress: Progress {
                pid: std::process::id(),
                phase: Phase::Agents,
                current: String::new(),
                done: 0,
                total: 0,
                started: crate::walk::unix_now(),
                finished: 0,
                notes: vec![],
                error: None,
            },
        };
        report.save();
        report
    }

    fn phase(&mut self, phase: Phase, total: usize) {
        self.progress.phase = phase;
        self.progress.total = total;
        self.progress.done = 0;
        self.progress.current.clear();
        self.save();
    }

    fn step(&mut self, current: &str, done: usize) {
        self.progress.current = current.to_owned();
        self.progress.done = done;
        self.save();
    }

    fn note(&mut self, note: &str) {
        self.progress.notes.push(note.to_owned());
        self.save();
    }

    fn finish(&mut self, phase: Phase, error: Option<String>) {
        self.progress.phase = phase;
        self.progress.error = error;
        self.progress.done = self.progress.total;
        self.progress.current.clear();
        self.progress.finished = crate::walk::unix_now();
        self.save();
    }

    fn save(&self) {
        let Ok(text) = serde_json::to_string(&self.progress) else {
            return;
        };
        let tmp = self
            .path
            .with_extension(format!("json.{}.tmp", std::process::id()));
        if std::fs::write(&tmp, text).is_ok() && std::fs::rename(&tmp, &self.path).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }
}

/// `true` si el proceso `pid` sigue vivo.
#[cfg(windows)]
fn alive(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    // SAFETY: llamadas a la API de Windows con un handle que se cierra en el mismo bloque.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let mut code = 0u32;
        let ok = GetExitCodeProcess(handle, &mut code) != 0;
        CloseHandle(handle);
        ok && code == STILL_ACTIVE as u32
    }
}

/// `true` si el proceso `pid` sigue vivo (`kill -0`, igual en GNU y BSD).
#[cfg(not(windows))]
fn alive(pid: u32) -> bool {
    std::process::Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::TempPath;
    use serde_json::json;

    /// Un proyecto con dos archivos y un historial de Claude que los toca en un turno.
    fn fixture(tmp: &Path) -> (PathBuf, PathBuf, String) {
        let home = tmp.join("home");
        let root = crate::index::absolute(&tmp.join("repo"));
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::create_dir_all(root.join(".git")).unwrap(); // raíz del proyecto (sin git real)
        for f in ["src/a.rs", "src/b.rs"] {
            std::fs::write(root.join(f), "x").unwrap();
        }
        let projects = home.join(".claude/projects/p");
        std::fs::create_dir_all(&projects).unwrap();
        let cwd = root.to_string_lossy().to_string();
        let lines = [
            json!({"type":"user","cwd":cwd,"message":{"content":"hola"}}),
            json!({"type":"assistant","cwd":cwd,"message":{"content":[
                {"type":"tool_use","name":"Grep","input":{"pattern":"refresh token"}},
                {"type":"tool_use","name":"Read","input":{"file_path":"src/a.rs"}},
                {"type":"tool_use","name":"Edit","input":{"file_path":"src/b.rs"}}]}}),
        ];
        let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
        std::fs::write(projects.join("s.jsonl"), text).unwrap();
        (home, root.clone(), crate::stats::key(&root))
    }

    #[test]
    fn explore_learns_from_history_and_does_not_count_twice() {
        let tmp = TempPath::new("mem-explore");
        let (home, _root, key) = fixture(&tmp);
        let dir = tmp.join("memory");
        let summary = explore(&dir, &home, 300).unwrap();
        assert_eq!(summary.turns, 1);
        explore(&dir, &home, 300).unwrap();
        let store = Store::open(&super::super::db_path(&dir)).unwrap();
        let n = store::neighbors(store.conn(), &key, "src/a.rs", 5).unwrap();
        assert_eq!(n[0].path, "src/b.rs");
        assert_eq!(n[0].used, 1.0, "explorar dos veces no suma dos veces");
        let fp = crate::stats::fingerprint(["refresh token"]);
        assert_eq!(
            store::by_query(store.conn(), &key, &fp, 3).unwrap()[0].0,
            "src/a.rs"
        );
        let progress = progress(&dir).unwrap();
        assert_eq!(progress.phase, Phase::Done);
        assert!(running(&dir).is_none());
    }

    #[test]
    fn explore_prunes_deleted_files_and_roots() {
        let tmp = TempPath::new("mem-explore-prune");
        let (home, root, key) = fixture(&tmp);
        let dir = tmp.join("memory");
        explore(&dir, &home, 300).unwrap();
        std::fs::remove_file(root.join("src/b.rs")).unwrap();
        let summary = explore(&dir, &home, 300).unwrap();
        assert_eq!(summary.pruned, 1);
        let store = Store::open(&super::super::db_path(&dir)).unwrap();
        assert!(
            store::neighbors(store.conn(), &key, "src/a.rs", 5)
                .unwrap()
                .is_empty()
        );
        drop(store);
        std::fs::remove_dir_all(&root).unwrap();
        explore(&dir, &home, 300).unwrap();
        let store = Store::open(&super::super::db_path(&dir)).unwrap();
        assert!(store::projects(store.conn()).unwrap().is_empty());
    }

    #[test]
    fn a_live_lock_blocks_a_second_exploration_and_a_dead_one_does_not() {
        let tmp = TempPath::new("mem-explore-lock");
        let dir = tmp.join("memory");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(LOCK), std::process::id().to_string()).unwrap();
        assert!(explore(&dir, &tmp, 300).is_err());
        // un PID que no existe
        std::fs::write(dir.join(LOCK), "4294967294").unwrap();
        assert!(explore(&dir, &tmp, 300).is_ok());
        assert!(!dir.join(LOCK).exists());
    }

    #[test]
    fn a_replaced_history_is_read_from_the_start() {
        let tmp = TempPath::new("mem-explore-replaced");
        let (home, _root, key) = fixture(&tmp);
        let dir = tmp.join("memory");
        explore(&dir, &home, 300).unwrap();
        let file = home.join(".claude/projects/p/s.jsonl");
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::write(&file, format!("{{\"type\":\"x\"}}\n{text}")).unwrap();
        explore(&dir, &home, 300).unwrap();
        let store = Store::open(&super::super::db_path(&dir)).unwrap();
        let n = store::neighbors(store.conn(), &key, "src/a.rs", 5).unwrap();
        assert_eq!(n[0].used, 2.0);
    }
}
