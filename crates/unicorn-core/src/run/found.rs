//! Lo que devuelve cualquier herramienta, normalizado: líneas, archivos, conteos o contenido.
use std::fmt;
use std::path::Path;
use std::time::Duration;

/// Una línea de `rg`/`grep`/`Select-String`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// Ruta como la dio la herramienta (con `/`).
    pub path: String,
    /// 1-based.
    pub line: u32,
    pub text: String,
    /// Línea de contexto (`-A/-B/-C`), no una coincidencia.
    pub context: bool,
}

/// Contenido de un archivo (`cat`, `head`, `sed -n`…).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Content {
    /// Archivo leído, si se sabe (uno solo).
    pub path: Option<String>,
    /// Número de la primera línea de `text` en el archivo (1-based).
    pub first_line: u32,
    pub lines: Vec<String>,
    /// Líneas totales del archivo, si se conocen (para sugerir rangos).
    pub total_lines: Option<u32>,
}

/// Resultados normalizados.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    Lines(Vec<Hit>),
    /// Rutas (directorios con `/` final).
    Files(Vec<String>),
    Counts(Vec<(String, u64)>),
    Content(Content),
}

impl Found {
    /// Las rutas de las coincidencias o de la lista, en orden y con repetidas; vacío en conteos y
    /// contenido.
    pub fn paths(&self) -> Vec<&str> {
        match self {
            Found::Lines(hits) => hits.iter().map(|h| h.path.as_str()).collect(),
            Found::Files(paths) => paths.iter().map(String::as_str).collect(),
            Found::Counts(_) | Found::Content(_) => vec![],
        }
    }

    /// Deja las coincidencias o rutas cuya ruta acepta `keep` y devuelve cuántas quedan; los
    /// conteos y el contenido no se tocan (0).
    pub fn retain_paths(&mut self, keep: &mut impl FnMut(&str) -> bool) -> usize {
        match self {
            Found::Lines(hits) => {
                hits.retain(|h| keep(&h.path));
                hits.len()
            }
            Found::Files(paths) => {
                paths.retain(|p| keep(p));
                paths.len()
            }
            Found::Counts(_) | Found::Content(_) => 0,
        }
    }

    pub fn is_empty(&self) -> bool {
        match self {
            Found::Lines(h) => h.iter().all(|h| h.context),
            Found::Files(f) => f.is_empty(),
            Found::Counts(c) => c.iter().all(|(_, n)| *n == 0),
            Found::Content(c) => c.lines.is_empty(),
        }
    }

    /// Caracteres que habría impreso la herramienta sola, en su formato (`ruta:línea:texto`,
    /// `ruta`, `ruta:n` o las líneas), con el salto de línea de cada una.
    pub fn raw_chars(&self) -> usize {
        let len = |s: &str| s.chars().count();
        match self {
            Found::Lines(hits) => hits
                .iter()
                .map(|h| len(&h.path) + digits(u64::from(h.line)) + len(&h.text) + 3)
                .sum(),
            Found::Files(files) => files.iter().map(|f| len(f) + 1).sum(),
            Found::Counts(counts) => counts.iter().map(|(p, n)| len(p) + digits(*n) + 2).sum(),
            Found::Content(c) => c.lines.iter().map(|l| len(l) + 1).sum(),
        }
    }
}

/// Cifras de `n` en decimal.
fn digits(n: u64) -> usize {
    n.checked_ilog10().map_or(1, |d| d as usize + 1)
}

/// El tope que cortó una salida: lo que falta no se leyó.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cut {
    /// Líneas leídas (`[run] max_lines`).
    Lines(usize),
    /// Plazo vencido (`[run] timeout_secs`).
    Time(Duration),
}

impl fmt::Display for Cut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Cut::Lines(n) => write!(f, "{n} lines"),
            Cut::Time(limit) => write!(f, "the {} s time limit", limit.as_secs_f64()),
        }
    }
}

/// Salida de una herramienta, ya leída.
#[derive(Debug, Clone)]
pub struct Output {
    pub found: Found,
    /// El tope que la cortó, si no se leyó entera.
    pub cut: Option<Cut>,
    /// La herramienta falló (flag inválido, ruta que no existe): su mensaje.
    pub error: Option<String>,
    /// Avisos (`NOTE: -x ignored (built-in rg)`).
    pub notes: Vec<String>,
    /// Quién respondió: `rg` o `built-in rg`.
    pub engine: String,
}

impl Output {
    pub fn new(found: Found, engine: impl Into<String>) -> Self {
        Self {
            found,
            cut: None,
            error: None,
            notes: vec![],
            engine: engine.into(),
        }
    }
}

/// Ruta con `/`, sin `./` inicial, relativa a `cwd` si es absoluta y está dentro.
pub fn tidy_path(path: &str, cwd: &Path) -> String {
    let p = path.replace('\\', "/");
    let cwd_s = cwd.to_string_lossy().replace('\\', "/");
    let cwd_s = cwd_s.trim_end_matches('/');
    let rel = if cfg!(windows) {
        let lower = p.to_lowercase();
        let prefix = format!("{}/", cwd_s.to_lowercase());
        lower
            .starts_with(&prefix)
            .then(|| p[prefix.len()..].to_owned())
    } else {
        p.strip_prefix(&format!("{cwd_s}/")).map(str::to_owned)
    };
    let p = rel.unwrap_or(p);
    p.strip_prefix("./").map(str::to_owned).unwrap_or(p)
}

/// Lee `ruta\0línea:texto` (coincidencia) o `ruta\0línea-texto` (contexto), como lo dan `rg -0`,
/// `grep -Z` y el `Select-String` armado por Unicorn. Los separadores `--` se ignoran.
pub fn parse_null_lines(lines: &[String], cwd: &Path) -> Vec<Hit> {
    lines
        .iter()
        .filter_map(|l| {
            let (path, rest) = l.split_once('\0')?;
            let digits = rest.chars().take_while(char::is_ascii_digit).count();
            let line: u32 = rest[..digits].parse().ok()?;
            let sep = rest[digits..].chars().next()?;
            let text = rest[digits + 1..].to_owned();
            Some(Hit {
                path: tidy_path(path, cwd),
                line,
                text,
                context: sep == '-',
            })
        })
        .collect()
}

/// `ruta\0n` (`rg -c -0`, `grep -c --null`) o `ruta:n`.
pub fn parse_counts(lines: &[String], cwd: &Path) -> Vec<(String, u64)> {
    lines
        .iter()
        .filter_map(|l| {
            let (path, n) = l.split_once('\0').or_else(|| l.rsplit_once(':'))?;
            Some((tidy_path(path, cwd), n.trim().parse().ok()?))
        })
        // `grep -c` también lista los archivos con 0
        .filter(|(_, n)| *n > 0)
        .collect()
}

/// Una ruta por línea (`-l`, `--files`, `find`, `Get-ChildItem` armado por Unicorn).
pub fn parse_files(lines: &[String], cwd: &Path) -> Vec<String> {
    lines
        .iter()
        .map(|l| l.trim_end_matches('\0'))
        .filter(|l| !l.trim().is_empty())
        .map(|l| tidy_path(l, cwd))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn null_separated_lines_keep_paths_with_colons_and_dashes() {
        let cwd = Path::new("/repo");
        let hits = parse_null_lines(
            &s(&[
                "src/a-b.rs\x0012:fn x() {",
                "src/a-b.rs\x0013-  y",
                "--",
                "/repo/c.rs\x007:a:b",
            ]),
            cwd,
        );
        assert_eq!(hits.len(), 3);
        assert_eq!((hits[0].path.as_str(), hits[0].line), ("src/a-b.rs", 12));
        assert!(hits[1].context && !hits[0].context);
        assert_eq!(
            (hits[2].path.as_str(), hits[2].text.as_str()),
            ("c.rs", "a:b")
        );
    }

    #[test]
    fn counts_and_files() {
        let cwd = Path::new("/repo");
        assert_eq!(
            parse_counts(&s(&["a.rs\x003", "b:c.rs:4"]), cwd),
            vec![("a.rs".into(), 3), ("b:c.rs".into(), 4)]
        );
        assert_eq!(parse_files(&s(&["./x/y.rs", ""]), cwd), vec!["x/y.rs"]);
    }

    #[test]
    fn raw_size_is_what_the_tool_would_print() {
        let hit = Hit {
            path: "a.rs".into(),
            line: 12,
            text: "fn x()".into(),
            context: false,
        };
        // "a.rs:12:fn x()\n"
        assert_eq!(Found::Lines(vec![hit]).raw_chars(), 15);
        assert_eq!(Found::Files(s(&["a.rs", "b/"])).raw_chars(), 8);
        assert_eq!(Found::Counts(vec![("a.rs".into(), 0)]).raw_chars(), 7);
        let content = Content {
            path: None,
            first_line: 1,
            lines: s(&["ñu", ""]),
            total_lines: None,
        };
        assert_eq!(Found::Content(content).raw_chars(), 4);
    }
}
