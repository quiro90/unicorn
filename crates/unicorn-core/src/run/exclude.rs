//! Las exclusiones de un comando: cuáles levanta lo que nombra y cómo se aplican a su salida. Se
//! filtra lo que devolvió la herramienta (real o respaldo), antes del ranking: a la herramienta real
//! no se le agrega ningún flag.
use std::collections::HashMap;

use super::args::{self, Arg};
use super::builtin::{self, Written};
use super::found::{Found, Output};
use super::tool::{Family, Tool};
use crate::exclude::Exclusions;

/// Saca de `out` lo excluido, sin aviso. Un contenido no se toca: la IA pidió ese archivo.
pub(super) fn apply(out: &mut Output, exclusions: &Exclusions) {
    // una búsqueda trae muchas líneas del mismo archivo
    let mut judged: HashMap<String, bool> = HashMap::new();
    let mut keep = |path: &str| {
        if let Some(&kept) = judged.get(path) {
            return kept;
        }
        let kept = !exclusions.hides_listed(path);
        judged.insert(path.to_owned(), kept);
        kept
    };
    match &mut out.found {
        Found::Counts(counts) => counts.retain(|(path, _)| keep(path)),
        found => {
            found.retain_paths(&mut keep);
        }
    }
}

/// Las rutas y los globs que escribió la IA en el comando (no el texto que busca).
pub(super) fn named(tool: Tool, parsed: &[Arg]) -> Vec<String> {
    let pattern_first = tool.family() == Family::Search
        && matches!(builtin::written(tool, parsed), Written::Positional(_));
    let mut names: Vec<String> = args::positionals(parsed)
        .into_iter()
        .skip(usize::from(pattern_first))
        .map(str::to_owned)
        .collect();
    let globs = [
        "-g",
        "--glob",
        "--iglob",
        "--include",
        "-name",
        "-iname",
        "-path",
        "-ipath",
        "-wholename",
        "-iwholename",
        "-P",
        "--search-path",
        "--base-directory",
    ];
    names.extend(args::values(parsed, &globs).into_iter().map(str::to_owned));
    if tool.is_powershell() {
        names.extend(
            args::values_ci(parsed, &["-path", "-literalpath", "-filter", "-include"])
                .into_iter()
                .map(str::to_owned),
        );
        names = names
            .iter()
            .flat_map(|n| builtin::split_ps_list(n))
            .collect();
    }
    // `-g '!dist/**'` la nombra para sacarla
    names.retain(|n| !n.starts_with('!'));
    names
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::found::Hit;
    use std::path::Path;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn hides_lines_files_and_counts_without_a_note() {
        let exclusions = Exclusions::new(&s(&["dist/", "*.min.js"]), Path::new("."));
        let hit = |path: &str| Hit {
            path: path.into(),
            line: 1,
            text: "x".into(),
            context: false,
        };
        for (mut found, want) in [
            (
                Found::Lines(vec![
                    hit("dist/a.rs"),
                    hit("src/a.rs"),
                    hit("web/app.min.js"),
                ]),
                Found::Lines(vec![hit("src/a.rs")]),
            ),
            (
                Found::Files(s(&["dist/", "src/b.rs"])),
                Found::Files(s(&["src/b.rs"])),
            ),
            (
                Found::Counts(vec![("dist/x.rs".into(), 3), ("src/x.rs".into(), 1)]),
                Found::Counts(vec![("src/x.rs".into(), 1)]),
            ),
        ] {
            let mut out = Output::new(std::mem::replace(&mut found, Found::Files(vec![])), "rg");
            apply(&mut out, &exclusions);
            assert_eq!(out.found, want);
            assert!(out.notes.is_empty());
        }
    }

    #[test]
    fn names_are_paths_and_globs_but_not_the_searched_text() {
        let names = |tool: Tool, argv: &[&str]| named(tool, &tool.scan(&s(argv)));
        assert_eq!(names(Tool::Rg, &["dist/", "src"]), ["src"]);
        assert_eq!(names(Tool::Rg, &["-e", "x", "dist/"]), ["dist/"]);
        assert_eq!(
            names(Tool::Rg, &["x", "-g", "*.min.js", "-g", "!dist/**"]),
            ["*.min.js"]
        );
        assert_eq!(
            names(Tool::Find, &[".git", "-name", "*.min.js"]),
            [".git", "*.min.js"]
        );
        assert_eq!(
            names(Tool::GetChildItem, &["-Path", "src,dist", "-Recurse"]),
            ["src", "dist"]
        );
    }
}
