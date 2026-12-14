//! `[search] exclude`: lo que no aparece cuando la IA explora (búsquedas, listados, anexos y la
//! salida de `post-tool`). Es la única regla de rutas ocultas y se configura entera.
//!
//! Los patrones usan la sintaxis de `.gitignore` y se anclan en la raíz del proyecto, así valen igual
//! desde una subcarpeta. Nombrar algo excluido (`ls .git/`, `find -name '*.min.js'`) levanta esa
//! exclusión para ese comando: la IA lo pidió. La lectura de un archivo no pasa por acá.
//!
//! Las memorias de archivos y de sesiones no la usan: tienen sus propias fuentes.
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use ignore::Match;
use ignore::gitignore::{Gitignore, GitignoreBuilder};

use crate::walk::{normalize, strip_root, to_slash};

/// Exclusiones sin configurar.
pub const DEFAULT: [&str; 3] = ["*.min.js", ".git/", ".unicorn/"];

#[derive(Debug, Clone)]
pub struct Exclusions {
    globs: Vec<String>,
    /// `None` sin ninguna exclusión.
    matcher: Option<Arc<Gitignore>>,
    root: PathBuf,
    cwd: PathBuf,
}

impl Exclusions {
    /// Las de `globs` para un comando que corre en `cwd`. Estar parado dentro de algo excluido
    /// cuenta como nombrarlo.
    pub fn new(globs: &[String], cwd: &Path) -> Self {
        let cwd = crate::index::absolute(cwd);
        let exclusions = Self {
            globs: globs.to_vec(),
            matcher: matcher(globs),
            root: crate::stats::project_root(&cwd),
            cwd,
        };
        exclusions.naming(["."])
    }

    /// Las de [`DEFAULT`], para los recorridos que no vienen de un comando de la IA.
    pub fn defaults() -> Self {
        Self::new(&DEFAULT.map(str::to_owned), Path::new("."))
    }

    /// Las mismas sin las que cubren alguno de `names`: rutas o globs que escribió la IA.
    pub fn naming<S: AsRef<Path>>(mut self, names: impl IntoIterator<Item = S>) -> Self {
        for name in names {
            // una ruta puede estar cubierta por más de un patrón, pero nunca por más de los que hay
            for _ in 0..self.globs.len() {
                let Some(glob) = self.covering(name.as_ref(), true) else {
                    break;
                };
                // `ignore` guarda el patrón sin sus espacios finales
                self.globs.retain(|g| g.trim_end() != glob.trim_end());
                self.matcher = matcher(&self.globs);
            }
        }
        self
    }

    /// `path` (absoluta o relativa a la carpeta del comando) o una carpeta que la contiene está
    /// excluida. Una ruta de otro proyecto se juzga igual, salvo los patrones anclados a la raíz.
    pub fn hides(&self, path: &Path, is_dir: bool) -> bool {
        self.covering(path, is_dir).is_some()
    }

    /// [`Exclusions::hides`] de una ruta de un listado, que puede ser una carpeta sin su `/` final:
    /// el disco se mira solo si eso cambia la respuesta.
    pub fn hides_listed(&self, path: &str) -> bool {
        let bare = Path::new(path.trim_end_matches('/'));
        self.hides(bare, path.ends_with('/'))
            || (self.hides(bare, true) && self.cwd.join(bare).is_dir())
    }

    /// El patrón que cubre `path`.
    fn covering(&self, path: &Path, is_dir: bool) -> Option<String> {
        let matcher = self.matcher.as_ref()?;
        let abs = normalize(&self.cwd.join(path));
        let rel = strip_root(&abs, &self.root).unwrap_or_else(|| outside(&abs));
        if rel.is_empty() {
            return None;
        }
        match matcher.matched_path_or_any_parents(&rel, is_dir) {
            Match::Ignore(glob) => Some(glob.original().to_owned()),
            _ => None,
        }
    }
}

/// Una ruta de afuera del proyecto, sin la unidad ni la barra inicial.
fn outside(abs: &Path) -> String {
    let parts: PathBuf = abs
        .components()
        .filter(|c| matches!(c, Component::Normal(_)))
        .collect();
    to_slash(&parts)
}

fn matcher(globs: &[String]) -> Option<Arc<Gitignore>> {
    if globs.is_empty() {
        return None;
    }
    let mut builder = GitignoreBuilder::new("");
    for glob in globs {
        // `Config::parse` ya validó cada línea
        let _ = builder.add_line(None, glob);
    }
    builder.build().ok().map(Arc::new)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::TempPath;

    fn project(name: &str) -> TempPath {
        let tmp = TempPath::new(name);
        for dir in [".git", "dist", "docs/privado", "src"] {
            std::fs::create_dir_all(tmp.join(dir)).unwrap();
        }
        tmp
    }

    fn exclusions(globs: &[&str], cwd: &Path) -> Exclusions {
        let globs: Vec<String> = globs.iter().map(|g| g.to_string()).collect();
        Exclusions::new(&globs, cwd)
    }

    #[test]
    fn patterns_are_anchored_to_the_project_from_any_folder() {
        let tmp = project("exclude-anchor");
        let globs = ["dist/", "docs/privado/", "*.min.js"];
        let root = exclusions(&globs, &tmp);
        assert!(root.hides(Path::new("dist/a.rs"), false));
        assert!(root.hides(Path::new("backup.zip/dist/a.rs"), false));
        assert!(root.hides(&tmp.join("web/app.min.js"), false));
        assert!(!root.hides(Path::new("src/dist.rs"), false));
        let sub = exclusions(&globs, &tmp.join("docs"));
        assert!(sub.hides(Path::new("privado/nota.md"), false));
        assert!(sub.hides(Path::new("../dist/a.rs"), false));
        assert!(!sub.hides(Path::new("guia.md"), false));
        // otro proyecto: valen los patrones sueltos, no los anclados
        assert!(root.hides(Path::new("/otro/lugar/dist/a.rs"), false));
        assert!(!root.hides(Path::new("/otro/docs/privado/a.md"), false));
    }

    #[test]
    fn naming_something_lifts_only_its_exclusion() {
        let tmp = project("exclude-naming");
        let all = exclusions(&["dist/", "*.min.js", ".git/"], &tmp);
        let git = all.clone().naming([".git/"]);
        assert!(!git.hides(Path::new(".git/config"), false));
        assert!(git.hides(Path::new("dist/a.rs"), false));
        let glob = all.clone().naming(["*.min.js"]);
        assert!(!glob.hides(Path::new("web/app.min.js"), false));
        assert!(glob.hides(Path::new(".git/config"), false));
        assert!(
            !all.naming(["dist/**/*.rs"])
                .hides(Path::new("dist/a.rs"), false)
        );
        // con espacios al final o repetido también se levanta (y termina)
        let padded = exclusions(&["dist/ ", "dist/", "**/dist/"], &tmp).naming(["dist"]);
        assert!(!padded.hides(Path::new("dist/a.rs"), false));
        // parado adentro
        let inside = exclusions(&["dist/"], &tmp.join("dist"));
        assert!(!inside.hides(Path::new("a.rs"), false));
    }

    #[test]
    fn a_listed_folder_is_recognized_without_its_slash() {
        let tmp = project("exclude-listed");
        std::fs::write(tmp.join("src/dist"), "un archivo").unwrap();
        let e = exclusions(&["dist/"], &tmp);
        assert!(e.hides_listed("dist") && e.hides_listed("dist/"));
        assert!(!e.hides_listed("src/dist"));
    }

    #[test]
    fn without_patterns_nothing_is_hidden() {
        let tmp = project("exclude-none");
        assert!(!exclusions(&[], &tmp).hides(Path::new(".git/config"), false));
        assert!(Exclusions::defaults().hides(Path::new(".git/config"), false));
    }
}
