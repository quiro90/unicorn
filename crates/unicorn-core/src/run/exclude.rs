//! `[search] exclude`: rutas que nunca se muestran, con la sintaxis de `.gitignore` y relativas al
//! directorio de la búsqueda. Se aplica a lo que devolvió la herramienta (real o respaldo), antes
//! del ranking: a la herramienta real no se le agrega ningún flag.
use std::collections::HashSet;
use std::path::Path;

use ignore::gitignore::{Gitignore, GitignoreBuilder};

use super::found::{Found, Output, tidy_path};
use super::page::plural;

/// Saca de `out` las rutas excluidas y deja un aviso con cuántos archivos se ocultaron. Una
/// lectura (`cat ARCHIVO`) no se toca: la IA pidió ese archivo.
pub(super) fn apply(out: &mut Output, globs: &[String], cwd: &Path) {
    let Some(matcher) = matcher(globs, cwd) else {
        return;
    };
    let mut hidden: HashSet<String> = HashSet::new();
    let mut keep = |path: &str| {
        let excluded = is_excluded(&matcher, path, cwd);
        if excluded {
            hidden.insert(path.to_owned());
        }
        !excluded
    };
    match &mut out.found {
        Found::Lines(hits) => hits.retain(|h| keep(&h.path)),
        Found::Files(files) => files.retain(|f| keep(f)),
        Found::Counts(counts) => counts.retain(|(p, _)| keep(p)),
        Found::Content(_) => {}
    }
    if !hidden.is_empty() {
        out.notes.push(format!(
            "NOTE: {} hidden by [search] exclude",
            plural(hidden.len(), "file", "files")
        ));
    }
}

/// Las exclusiones como un `.gitignore` con raíz en `cwd`; `None` si no hay ninguna.
fn matcher(globs: &[String], cwd: &Path) -> Option<Gitignore> {
    if globs.is_empty() {
        return None;
    }
    let mut builder = GitignoreBuilder::new(cwd);
    for g in globs {
        // `Config::parse` ya validó cada línea
        let _ = builder.add_line(None, g);
    }
    builder.build().ok()
}

/// Una ruta fuera de `cwd` queda absoluta y no se juzga: las exclusiones son del proyecto.
fn is_excluded(matcher: &Gitignore, path: &str, cwd: &Path) -> bool {
    let rel = tidy_path(path, cwd);
    if Path::new(&rel).is_absolute() || rel.starts_with("../") {
        return false;
    }
    let dir = rel.ends_with('/');
    matcher
        .matched_path_or_any_parents(rel.trim_end_matches('/'), dir)
        .is_ignore()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::found::Hit;

    fn hit(path: &str) -> Hit {
        Hit {
            path: path.into(),
            line: 1,
            text: "x".into(),
            context: false,
        }
    }

    #[test]
    fn hides_lines_files_and_counts_under_the_globs() {
        let cwd = Path::new("proj");
        let globs = vec!["dist/".to_owned(), "*.min.js".to_owned()];
        let mut lines = Output::new(
            Found::Lines(vec![
                hit("dist/a.rs"),
                hit("src/a.rs"),
                hit("web/app.min.js"),
            ]),
            "rg",
        );
        apply(&mut lines, &globs, cwd);
        let Found::Lines(kept) = &lines.found else {
            unreachable!()
        };
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].path, "src/a.rs");
        assert_eq!(lines.notes, ["NOTE: 2 files hidden by [search] exclude"]);

        let mut files = Output::new(
            Found::Files(vec!["dist/".into(), "src/b.rs".into()]),
            "find",
        );
        apply(&mut files, &globs, cwd);
        assert_eq!(files.found, Found::Files(vec!["src/b.rs".into()]));

        let mut counts = Output::new(
            Found::Counts(vec![("dist/x.rs".into(), 3), ("src/x.rs".into(), 1)]),
            "rg",
        );
        apply(&mut counts, &globs, cwd);
        assert_eq!(counts.found, Found::Counts(vec![("src/x.rs".into(), 1)]));
    }

    #[test]
    fn without_globs_nothing_changes() {
        let mut out = Output::new(Found::Lines(vec![hit("dist/a.rs")]), "rg");
        apply(&mut out, &[], Path::new("."));
        assert_eq!(out.found, Found::Lines(vec![hit("dist/a.rs")]));
        assert!(out.notes.is_empty());
    }
}
