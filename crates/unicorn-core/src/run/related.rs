//! Relaciones de código: las definiciones que usa el código mostrado y que la búsqueda no
//! trajo. Van como anexo corto (`-- related:`), solo si tienen que ver con la consulta, para que
//! el agente no gaste un turno en buscarlas. Sin parsear: llamadas por regex y definiciones con
//! los patrones de [`crate::definition::pattern`].
use std::collections::HashMap;
use std::path::Path;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use regex::Regex;

use super::analyze::{Intent, Unit};
use super::found::Hit;
use crate::chunk::is_code;
use crate::exclude::Exclusions;
use crate::neural::Model;
use crate::tokenize::split_identifier;
use crate::tokens::chars_for;

/// Nombres llamados que se buscan como máximo (más es tiempo sin ganancia).
const MAX_LOOKUPS: usize = 6;
/// Plazo de la búsqueda de definiciones: el anexo es un extra, no puede demorar la salida. En
/// los tests es holgado: con la suite en paralelo la máquina está cargada y 400 ms cortaban la
/// búsqueda antes de terminar (fallos intermitentes que no prueban nada de la lógica).
const DEADLINE: Duration = if cfg!(test) {
    Duration::from_secs(10)
} else {
    Duration::from_millis(400)
};
/// Caracteres de una firma.
const SIGNATURE_CHARS: usize = 160;

/// Una llamada: `name(`, `path::name(` o `.name(` (método).
static CALL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\.)?\b([A-Za-z_]\w{2,})\s*\(").expect("regex de llamada"));

/// Palabras de control y llamadas comunes de los lenguajes, que no son del proyecto.
const COMMON: [&str; 40] = [
    "if",
    "for",
    "while",
    "match",
    "return",
    "switch",
    "catch",
    "sizeof",
    "typeof",
    "elif",
    "and",
    "not",
    "Some",
    "None",
    "Ok",
    "Err",
    "Box",
    "Vec",
    "String",
    "vec",
    "format",
    "println",
    "eprintln",
    "write",
    "writeln",
    "assert",
    "assert_eq",
    "panic",
    "print",
    "len",
    "new",
    "from",
    "into",
    "range",
    "self",
    "super",
    "function",
    "def",
    "fn",
    "func",
];

/// Una definición encontrada.
#[derive(Debug, Clone, PartialEq)]
struct Found {
    name: String,
    path: String,
    line: u32,
    signature: String,
}

/// Dónde se buscan las definiciones y las llamadas.
pub(super) struct Place<'a> {
    pub cwd: &'a Path,
    pub exclusions: &'a Exclusions,
}

impl Place<'_> {
    /// Los archivos del proyecto, hasta el plazo.
    fn files(&self, deadline: Instant) -> Vec<crate::walk::SourceFile> {
        let mut q = crate::model::Query::new("");
        q.paths = vec![self.cwd.to_path_buf()];
        q.exclusions = Some(self.exclusions.clone());
        crate::walk::walk_all(&q, Some(deadline)).map_or_else(|_| vec![], |walked| walked.files)
    }
}

/// Líneas del anexo (con su cabecera), o vacío si no hay nada útil. `units` son los fragmentos
/// de la etapa alta; `max_shown` son las definiciones como máximo (`[output] related_max`; 0
/// apaga el anexo); `similar` da la similitud de cada firma con la consulta.
pub(super) fn annex(
    units: &[Unit],
    hits: &[Hit],
    intent: &Intent,
    place: &Place,
    budget_tokens: usize,
    max_shown: usize,
    similar: impl FnOnce(&str, &[String]) -> Option<Vec<Option<f32>>>,
) -> Vec<String> {
    let units: Vec<&Unit> = units.iter().filter(|u| is_code(&u.path)).collect();
    let query = query_phrase(intent);
    if units.is_empty() || budget_tokens == 0 || max_shown == 0 || query.is_empty() {
        return vec![];
    }
    let names = called_names(&units, hits, intent);
    let defs = if names.is_empty() {
        vec![]
    } else {
        let found: Vec<Found> = definitions(&names, &units, intent, place)
            .into_iter()
            .filter(|f| !inside(&units, f))
            .collect();
        relevant(found, intent, &query, similar)
            .into_iter()
            .take(max_shown)
            .collect()
    };
    let calls = callers(units[0], intent, place);
    render(&defs, calls.as_ref(), budget_tokens)
}

/// Quién llama al símbolo del primer resultado.
#[derive(Debug, Clone, PartialEq)]
struct Callers {
    name: String,
    count: usize,
    /// Las primeras ubicaciones (`ruta:línea`).
    places: Vec<String>,
}

/// Ubicaciones de llamadas que se muestran como ejemplo.
const CALLER_PLACES: usize = 2;

/// Las llamadas al símbolo del primer resultado, solo si la consulta lo nombra tal cual (es una
/// consulta de definición): cuántas y dónde, en archivos del mismo lenguaje, hasta el plazo.
fn callers(top: &Unit, intent: &Intent, place: &Place) -> Option<Callers> {
    let symbol = top.symbol.as_deref()?;
    let name = symbol
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .rfind(|w| !w.is_empty())?;
    let named = intent.idents.iter().any(|i| i == name) || intent.pattern.iter().any(|p| p == name);
    if !named || name.len() < 3 {
        return None;
    }
    let n = regex::escape(name);
    let call = Regex::new(&format!(r"\b{n}\s*\(")).ok()?;
    let definition = Regex::new(&crate::definition::pattern(name)).ok()?;
    let ext = extension(&top.path)?;
    let deadline = Instant::now() + DEADLINE;
    let mut out = Callers {
        name: name.to_owned(),
        count: 0,
        places: vec![],
    };
    for file in place.files(deadline) {
        if Instant::now() > deadline {
            break;
        }
        let path = relative(&file.abs, place.cwd);
        if extension(&path) != Some(ext) {
            continue;
        }
        let Ok(text) = crate::content::read_text(&file.abs).map(|t| t.text) else {
            continue;
        };
        if !text.contains(name) {
            continue;
        }
        for (i, line) in text.lines().enumerate() {
            let n = i as u32 + 1;
            let in_top = path == top.path && (top.lines[0]..=top.lines[1]).contains(&n);
            if in_top || !call.is_match(line) || definition.is_match(line) {
                continue;
            }
            out.count += 1;
            if out.places.len() < CALLER_PLACES {
                out.places.push(format!("{path}:{n}"));
            }
        }
    }
    (out.count > 0).then_some(out)
}

/// La consulta en palabras: `--words` o, sin ellas, el patrón.
fn query_phrase(intent: &Intent) -> String {
    if intent.phrase.is_empty() {
        intent.pattern.join(" ")
    } else {
        intent.phrase.clone()
    }
}

/// Nombres que llama el código mostrado, los que nombran la consulta primero y después por
/// frecuencia. Un método (`.x(`) cuenta solo si nombra la consulta: casi siempre es de la
/// biblioteca estándar.
fn called_names(units: &[&Unit], hits: &[Hit], intent: &Intent) -> Vec<String> {
    let defined: Vec<&str> = units.iter().filter_map(|u| u.symbol.as_deref()).collect();
    let mut count: HashMap<String, usize> = HashMap::new();
    let mut order: Vec<String> = vec![];
    for unit in units {
        for text in unit_lines(unit, hits) {
            for c in CALL.captures_iter(&text) {
                let name = &c[2];
                let method = c.get(1).is_some();
                if COMMON.contains(&name)
                    || defined.iter().any(|d| d.ends_with(name))
                    || (method && !names_the_query(intent, name))
                {
                    continue;
                }
                let n = count.entry(name.to_owned()).or_insert(0);
                if *n == 0 {
                    order.push(name.to_owned());
                }
                *n += 1;
            }
        }
    }
    order.sort_by_key(|n| (!names_the_query(intent, n), std::cmp::Reverse(count[n])));
    order.truncate(MAX_LOOKUPS);
    order
}

/// Texto de un fragmento: su cuerpo si el motor lo dio; si no, sus líneas.
fn unit_lines(unit: &Unit, hits: &[Hit]) -> Vec<String> {
    match &unit.body {
        Some(body) => body.iter().map(|(_, t)| t.clone()).collect(),
        None => unit.hits.iter().map(|&i| hits[i].text.clone()).collect(),
    }
}

/// El nombre comparte una palabra con la consulta (`parse_config` con "config").
fn names_the_query(intent: &Intent, name: &str) -> bool {
    let parts = split_identifier(name);
    if intent.has_ranking_words() {
        return intent.relates("", &parts.join(" "));
    }
    intent
        .pattern
        .iter()
        .any(|w| parts.iter().any(|p| p == &w.to_lowercase()))
}

/// La primera definición de cada nombre, en archivos del mismo lenguaje que el código mostrado:
/// primero los mostrados, después sus carpetas y, para los nombres que nombran la consulta, el
/// resto del proyecto hasta el plazo (recorrerlo todo por cada nombre costaba hasta 250 ms).
fn definitions(names: &[String], units: &[&Unit], intent: &Intent, place: &Place) -> Vec<Found> {
    let cwd = place.cwd;
    let deadline = Instant::now() + DEADLINE;
    let patterns: Vec<(String, Regex)> = names
        .iter()
        .filter_map(|n| {
            Regex::new(&crate::definition::pattern(n))
                .ok()
                .map(|r| (n.clone(), r))
        })
        .collect();
    let exts: Vec<&str> = units.iter().filter_map(|u| extension(&u.path)).collect();
    let same_language =
        |path: &str| is_code(path) && extension(path).is_some_and(|e| exts.contains(&e));
    let mut seen: Vec<String> = vec![];
    let mut found: Vec<Found> = vec![];
    let mut scan = |path: String, wanted: &dyn Fn(&str) -> bool, found: &mut Vec<Found>| {
        if seen.contains(&path) || !same_language(&path) {
            return;
        }
        if let Ok(text) = crate::content::read_text(&cwd.join(&path)).map(|t| t.text) {
            for (name, re) in patterns.iter().filter(|(n, _)| wanted(n)) {
                if found.iter().any(|f| &f.name == name) || !text.contains(name.as_str()) {
                    continue;
                }
                let def = text
                    .lines()
                    .enumerate()
                    .find(|(_, l)| re.is_match(l) && callable(l, name));
                if let Some((i, line)) = def {
                    found.push(Found {
                        name: name.clone(),
                        path: path.clone(),
                        line: i as u32 + 1,
                        signature: line.trim().to_owned(),
                    });
                }
            }
        }
        seen.push(path);
    };
    let all = |_: &str| true;
    for u in units {
        scan(u.path.clone(), &all, &mut found);
    }
    for dir in units
        .iter()
        .filter_map(|u| u.path.rsplit_once('/').map(|(d, _)| d))
    {
        let Ok(entries) = std::fs::read_dir(cwd.join(dir)) else {
            continue;
        };
        let visible = |p: &Path| p.is_file() && !place.exclusions.hides(p, false);
        for e in entries.flatten().filter(|e| visible(&e.path())) {
            scan(
                format!("{dir}/{}", e.file_name().to_string_lossy()),
                &all,
                &mut found,
            );
        }
    }
    let missing = |n: &str| names_the_query(intent, n) && !found.iter().any(|f| f.name == n);
    if patterns.iter().any(|(n, _)| missing(n)) {
        let wanted: Vec<String> = names.iter().filter(|n| missing(n)).cloned().collect();
        let wanted = |n: &str| wanted.iter().any(|w| w == n);
        for file in place.files(deadline) {
            if Instant::now() > deadline {
                break;
            }
            scan(relative(&file.abs, cwd), &wanted, &mut found);
        }
    }
    // en el orden de los nombres (los que nombran la consulta primero)
    found.sort_by_key(|f| names.iter().position(|n| n == &f.name));
    found
}

fn extension(path: &str) -> Option<&str> {
    path.rsplit('/').next()?.rsplit_once('.').map(|(_, e)| e)
}

/// La línea declara algo que se puede llamar: `name(`, `name<T>(` o un tipo (constructor). Deja
/// afuera un campo (`relevance: Relevance`) que el patrón de definición también acepta.
fn callable(line: &str, name: &str) -> bool {
    let n = regex::escape(name);
    Regex::new(&format!(
        r"\b{n}\s*[(<]|\b(?:struct|class|record|enum)\s+{n}\b"
    ))
    .is_ok_and(|re| re.is_match(line))
}

/// Ruta relativa a `cwd` con `/`, como la muestra la salida.
fn relative(abs: &Path, cwd: &Path) -> String {
    let cwd = std::path::absolute(cwd).unwrap_or_else(|_| cwd.to_path_buf());
    abs.strip_prefix(&cwd)
        .unwrap_or(abs)
        .to_string_lossy()
        .replace('\\', "/")
}

/// La definición ya está en un fragmento mostrado.
fn inside(units: &[&Unit], f: &Found) -> bool {
    units
        .iter()
        .any(|u| u.path == f.path && (u.lines[0]..=u.lines[1]).contains(&f.line))
}

/// Las que tienen que ver con la consulta: su nombre la nombra, o su firma se le parece (similitud
/// del modelo de código sobre su umbral alto).
fn relevant(
    found: Vec<Found>,
    intent: &Intent,
    query: &str,
    similar: impl FnOnce(&str, &[String]) -> Option<Vec<Option<f32>>>,
) -> Vec<Found> {
    let lexical: Vec<bool> = found
        .iter()
        .map(|f| names_the_query(intent, &f.name))
        .collect();
    let scores = if lexical.iter().all(|&l| l) {
        None
    } else {
        let signatures: Vec<String> = found.iter().map(|f| f.signature.clone()).collect();
        similar(query, &signatures)
    };
    found
        .into_iter()
        .enumerate()
        .filter(|(i, _)| {
            lexical[*i]
                || scores
                    .as_ref()
                    .and_then(|s| s[*i])
                    .is_some_and(|s| s >= Model::Code.high())
        })
        .map(|(_, f)| f)
        .collect()
}

/// Cabecera y una línea por definición, y la línea de llamadas, dentro del tope.
fn render(defs: &[Found], calls: Option<&Callers>, budget_tokens: usize) -> Vec<String> {
    let budget = chars_for(budget_tokens);
    let mut out: Vec<String> = vec![];
    let mut used = 0;
    let mut push = |line: String, out: &mut Vec<String>| {
        used += line.chars().count() + 1;
        let fits = used <= budget;
        if fits {
            out.push(line);
        }
        fits
    };
    if let Some(c) = calls {
        let line = format!(
            "-- related: {} is called in {} {}: {}",
            c.name,
            c.count,
            if c.count == 1 { "place" } else { "places" },
            c.places.join(", ")
        );
        push(line, &mut out);
    }
    let start = out.len();
    let header = "-- related: definitions used above:".to_owned();
    if !defs.is_empty() && push(header, &mut out) {
        for f in defs {
            let sig: String = f.signature.chars().take(SIGNATURE_CHARS).collect();
            if !push(format!("{}:{}: {sig}", f.path, f.line), &mut out) {
                break;
            }
        }
        // la cabecera sola no dice nada
        if out.len() == start + 1 {
            out.pop();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn annexed(
        units: &[Unit],
        hits: &[Hit],
        intent: &Intent,
        cwd: &Path,
        tokens: usize,
        shown: usize,
        similar: impl FnOnce(&str, &[String]) -> Option<Vec<Option<f32>>>,
    ) -> Vec<String> {
        let exclusions = &Exclusions::new(&[], cwd);
        let place = Place { cwd, exclusions };
        annex(units, hits, intent, &place, tokens, shown, similar)
    }

    fn project(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("unicorn-related-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(
            dir.join("src/main.rs"),
            "fn main() {\n    let c = parse_config(\"a\");\n    run(c);\n}\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("src/config.rs"),
            "pub fn parse_config(path: &str) -> Config {\n    todo!()\n}\n\npub fn helper() {}\n",
        )
        .unwrap();
        dir
    }

    fn shown(path: &str, lines: [u32; 2], body: &[&str]) -> Unit {
        Unit {
            path: path.into(),
            lines,
            symbol: Some("main".into()),
            score: 1.0,
            hits: vec![],
            body: Some(
                body.iter()
                    .enumerate()
                    .map(|(i, t)| (lines[0] + i as u32, (*t).to_owned()))
                    .collect(),
            ),
            coverage: 1.0,
            related: true,
        }
    }

    fn main_unit() -> Unit {
        shown(
            "src/main.rs",
            [1, 4],
            &[
                "fn main() {",
                "    let c = parse_config(\"a\");",
                "    run(c);",
                "}",
            ],
        )
    }

    fn intent(words: &str) -> Intent {
        Intent::new(&["main".into()], &[words.into()], &[])
    }

    #[test]
    fn a_called_definition_related_to_the_query_is_annexed() {
        let dir = project("called");
        let out = annexed(
            &[main_unit()],
            &[],
            &intent("config"),
            &dir,
            120,
            3,
            |_, _| None,
        );
        assert_eq!(
            out,
            [
                "-- related: definitions used above:",
                "src/config.rs:1: pub fn parse_config(path: &str) -> Config {",
            ]
        );
    }

    #[test]
    fn a_definition_already_shown_is_not_repeated() {
        let dir = project("shown");
        let config = shown(
            "src/config.rs",
            [1, 3],
            &[
                "pub fn parse_config(path: &str) -> Config {",
                "    todo!()",
                "}",
            ],
        );
        let out = annexed(
            &[main_unit(), config],
            &[],
            &intent("config"),
            &dir,
            120,
            3,
            |_, _| None,
        );
        assert!(out.is_empty(), "{out:?}");
    }

    #[test]
    fn an_unrelated_definition_needs_similarity_over_the_threshold() {
        let dir = project("similar");
        std::fs::write(dir.join("src/run.rs"), "pub fn run(c: Config) {}\n").unwrap();
        let low = annexed(
            &[main_unit()],
            &[],
            &intent("startup"),
            &dir,
            120,
            3,
            |_, t| Some(vec![Some(0.2); t.len()]),
        );
        assert!(low.is_empty(), "{low:?}");
        let high = annexed(
            &[main_unit()],
            &[],
            &intent("startup"),
            &dir,
            120,
            3,
            |_, t| {
                Some(
                    t.iter()
                        .map(|s| Some(if s.contains("run") { 0.6 } else { 0.1 }))
                        .collect(),
                )
            },
        );
        assert_eq!(high[1], "src/run.rs:1: pub fn run(c: Config) {}");
    }

    #[test]
    fn a_field_or_another_language_is_not_the_definition() {
        let dir = project("field");
        // la única "definición" de parse_config es un campo de Rust y una función de Python
        std::fs::write(
            dir.join("src/config.rs"),
            "pub struct Settings {
    pub parse_config: bool,
}
",
        )
        .unwrap();
        std::fs::write(
            dir.join("src/tool.py"),
            "def parse_config(path):
    pass
",
        )
        .unwrap();
        let out = annexed(
            &[main_unit()],
            &[],
            &intent("config"),
            &dir,
            120,
            3,
            |_, _| None,
        );
        assert!(out.is_empty(), "{out:?}");
    }

    #[test]
    fn a_definition_query_counts_its_callers() {
        let dir = project("callers");
        std::fs::write(
            dir.join("src/other.rs"),
            "fn other() {
    parse_config(\"b\");
}
",
        )
        .unwrap();
        let mut top = shown(
            "src/config.rs",
            [1, 3],
            &[
                "pub fn parse_config(path: &str) -> Config {",
                "    todo!()",
                "}",
            ],
        );
        top.symbol = Some("fn parse_config".into());
        let named = Intent::new(&["parse_config".into()], &["parse_config".into()], &[]);
        let out = annexed(&[top.clone()], &[], &named, &dir, 120, 3, |_, _| None);
        assert_eq!(out.len(), 1, "{out:?}");
        // `[output] related_max = 0` apaga el anexo
        assert!(annexed(&[top.clone()], &[], &named, &dir, 120, 0, |_, _| None).is_empty());
        assert!(out[0].starts_with("-- related: parse_config is called in 2 places: src/"));
        // sin nombrarlo, no es una consulta de definición
        assert!(annexed(&[top], &[], &intent("config"), &dir, 120, 3, |_, _| None).is_empty());
    }

    #[test]
    fn the_annex_respects_its_budget() {
        let dir = project("budget");
        assert!(
            annexed(
                &[main_unit()],
                &[],
                &intent("config"),
                &dir,
                0,
                3,
                |_, _| None
            )
            .is_empty()
        );
        // la cabecera sola no cabe con una línea: nada
        assert!(
            annexed(
                &[main_unit()],
                &[],
                &intent("config"),
                &dir,
                12,
                3,
                |_, _| { None }
            )
            .is_empty()
        );
    }
}
