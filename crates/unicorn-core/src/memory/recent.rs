//! Memoria corta: qué rutas recibió cada agente en cada proyecto, y cuándo. Si el agente vuelve a
//! buscar dentro de la ventana (`[memory] recent_secs`), casi siempre es porque lo entregado no
//! le alcanzó: lo ya visto baja al final y ve primero lo que no vio.
//!
//! La clave es el proyecto más la identidad del agente ([`crate::agent`]): dos sesiones en el
//! mismo proyecto no se pisan. Sin identidad, la clave queda solo con el proyecto. Guarda rutas
//! relativas a la raíz y, de `recall`, ids de puntos; nunca texto. Ante cualquier error, no hay
//! recuerdo y nada se rompe.
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const FILE: &str = "recent.json";
/// Entradas como máximo entre todos los proyectos y agentes: con la ventana corta alcanza de
/// sobra, y el archivo se lee en cada búsqueda.
const MAX_ENTRIES: usize = 2000;

/// Qué se le dio al agente: un resultado, una sugerencia de `-- often used with:` (no cuenta como
/// resultado ya visto) o un punto completo de `recall`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Shown,
    Suggested,
    Recalled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Entry {
    project: String,
    agent: String,
    kind: Kind,
    path: String,
    at: u64,
}

/// Lo recordado para un proyecto y un agente, listo para consultar y anotar.
pub struct Recent {
    file: PathBuf,
    root: PathBuf,
    cwd: PathBuf,
    project: String,
    agent: String,
    now: u64,
    entries: Vec<Entry>,
    /// Lo de este proyecto y este agente al cargar: ruta → hora (una salida puede traer miles
    /// de rutas para consultar).
    mine: HashMap<(Kind, String), u64>,
}

impl Recent {
    /// La memoria del agente que corre este proceso en el proyecto de `cwd`.
    pub fn load(cwd: &Path, window_secs: u64) -> Self {
        let (file, agent) = file_and_agent();
        Self::load_in(&file, cwd, &agent, window_secs, crate::walk::unix_now())
    }

    /// [`Recent::load`] con el archivo, el agente y la hora ya resueltos (para los tests).
    pub fn load_in(file: &Path, cwd: &Path, agent: &str, window_secs: u64, now: u64) -> Self {
        let root = crate::stats::project_root(cwd);
        let mut entries: Vec<Entry> = std::fs::read_to_string(file)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        entries.retain(|e| now.saturating_sub(e.at) < window_secs);
        let project = crate::stats::key(&root);
        let mine = entries
            .iter()
            .filter(|e| e.project == project && e.agent == agent)
            .map(|e| ((e.kind, e.path.clone()), e.at))
            .collect();
        Recent {
            file: file.to_path_buf(),
            project,
            root,
            cwd: crate::index::absolute(cwd),
            agent: agent.to_owned(),
            now,
            entries,
            mine,
        }
    }

    /// Hace cuántos segundos se le dio `path` (relativa a `cwd`) a este agente; `None` si no se
    /// le dio dentro de la ventana.
    pub fn age(&self, kind: Kind, path: &str) -> Option<u64> {
        self.age_of_key(kind, &self.relative(path)?)
    }

    /// [`Recent::age`] de algo que no es una ruta.
    pub fn age_of_key(&self, kind: Kind, key: &str) -> Option<u64> {
        let at = self.mine.get(&(kind, key.to_owned()))?;
        Some(self.now.saturating_sub(*at))
    }

    /// Las rutas (relativas a la raíz) que se le dieron a este agente dentro de la ventana,
    /// según lo cargado.
    pub fn paths(&self, kind: Kind) -> Vec<String> {
        let mut paths: Vec<String> = self
            .mine
            .keys()
            .filter(|(k, _)| *k == kind)
            .map(|(_, p)| p.clone())
            .collect();
        paths.sort();
        paths
    }

    /// Anota que se le dieron `paths` (relativas a `cwd`) ahora.
    pub fn remember(&mut self, kind: Kind, paths: &[String]) {
        let paths = paths.iter().filter_map(|p| self.relative(p)).collect();
        self.remember_keys(kind, paths);
    }

    /// [`Recent::remember`] de cosas que no son rutas.
    pub fn remember_keys(&mut self, kind: Kind, keys: Vec<String>) {
        for path in keys {
            let (project, agent, now) = (&self.project, &self.agent, self.now);
            let found = self.entries.iter_mut().find(|e| {
                e.project == *project && e.agent == *agent && e.kind == kind && e.path == path
            });
            match found {
                Some(e) => e.at = now,
                None => self.entries.push(Entry {
                    project: project.clone(),
                    agent: agent.clone(),
                    kind,
                    path,
                    at: now,
                }),
            }
        }
    }

    /// Escribe el archivo con lo más nuevo primero si pasa del tope; si falla, la próxima vez no
    /// hay recuerdo.
    pub fn save(mut self) {
        if self.entries.len() > MAX_ENTRIES {
            self.entries.sort_by_key(|e| std::cmp::Reverse(e.at));
            self.entries.truncate(MAX_ENTRIES);
        }
        if let Some(dir) = self.file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string(&self.entries) {
            let _ = std::fs::write(&self.file, text);
        }
    }

    fn relative(&self, path: &str) -> Option<String> {
        super::to_root(&self.root, &self.cwd, &[path.to_owned()])
            .into_iter()
            .next()
    }
}

/// `40 s ago` / `2 min ago`.
pub(crate) fn ago(secs: u64) -> String {
    if secs < 60 {
        format!("{secs} s ago")
    } else {
        format!("{} min ago", secs / 60)
    }
}

/// Dónde se guarda y quién pregunta.
#[cfg(not(test))]
fn file_and_agent() -> (PathBuf, String) {
    (
        crate::index::temp_state_dir().join(FILE),
        crate::agent::identity().unwrap_or_default(),
    )
}

/// En los tests del núcleo cada búsqueda es otro agente y el archivo es temporal: los tests no
/// se mezclan entre sí ni tocan el estado real.
#[cfg(test)]
fn file_and_agent() -> (PathBuf, String) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    (
        std::env::temp_dir().join(format!("unicorn-recent-{}.json", std::process::id())),
        format!("test-{}", CALLS.fetch_add(1, Ordering::Relaxed)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::TempPath;

    fn project(tmp: &TempPath) -> PathBuf {
        let root = tmp.join("proj");
        std::fs::create_dir_all(root.join(".git")).unwrap();
        std::fs::create_dir_all(root.join("src/a")).unwrap();
        root
    }

    #[test]
    fn remembers_within_the_window_and_forgets_after() {
        let tmp = TempPath::new("recent-window");
        let root = project(&tmp);
        let file = tmp.join(FILE);
        let mut r = Recent::load_in(&file, &root, "a", 120, 1000);
        r.remember(Kind::Shown, &["src/x.rs".to_owned()]);
        r.save();
        let r = Recent::load_in(&file, &root, "a", 120, 1040);
        assert_eq!(r.age(Kind::Shown, "src/x.rs"), Some(40));
        assert_eq!(r.age(Kind::Suggested, "src/x.rs"), None);
        let r = Recent::load_in(&file, &root, "a", 120, 1120);
        assert_eq!(r.age(Kind::Shown, "src/x.rs"), None);
    }

    #[test]
    fn another_agent_sees_nothing_and_subfolders_match() {
        let tmp = TempPath::new("recent-agents");
        let root = project(&tmp);
        let file = tmp.join(FILE);
        let mut r = Recent::load_in(&file, &root.join("src"), "a", 120, 10);
        r.remember(Kind::Shown, &["a/y.rs".to_owned()]);
        r.save();
        let other = Recent::load_in(&file, &root, "b", 120, 11);
        assert_eq!(other.age(Kind::Shown, "src/a/y.rs"), None);
        let same = Recent::load_in(&file, &root.join("src/a"), "a", 120, 11);
        assert_eq!(same.age(Kind::Shown, "y.rs"), Some(1));
        assert_eq!(same.paths(Kind::Shown), vec!["src/a/y.rs".to_owned()]);
    }

    #[test]
    fn recalled_points_and_paths_do_not_mix() {
        let tmp = TempPath::new("recent-keys");
        let root = project(&tmp);
        let file = tmp.join(FILE);
        let mut r = Recent::load_in(&file, &root, "a", 120, 10);
        r.remember_keys(Kind::Recalled, vec!["7".to_owned()]);
        r.save();
        // desde una subcarpeta también: la clave no es una ruta
        let r = Recent::load_in(&file, &root.join("src"), "a", 120, 15);
        assert_eq!(r.age_of_key(Kind::Recalled, "7"), Some(5));
        assert_eq!(r.age_of_key(Kind::Shown, "7"), None);
        assert!(r.paths(Kind::Shown).is_empty());
    }

    #[test]
    fn keeps_the_newest_entries_over_the_limit() {
        let tmp = TempPath::new("recent-limit");
        let root = project(&tmp);
        let file = tmp.join(FILE);
        let mut r = Recent::load_in(&file, &root, "a", 900, 0);
        let old: Vec<String> = (0..MAX_ENTRIES).map(|i| format!("old{i}.rs")).collect();
        r.remember(Kind::Shown, &old);
        r.now = 5;
        r.remember(Kind::Shown, &["new.rs".to_owned()]);
        r.save();
        let r = Recent::load_in(&file, &root, "a", 900, 6);
        assert_eq!(r.paths(Kind::Shown).len(), MAX_ENTRIES);
        assert_eq!(r.age(Kind::Shown, "new.rs"), Some(1));
    }
}
