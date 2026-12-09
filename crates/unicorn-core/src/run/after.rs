//! La salida de un comando que la IA ya corrió por su cuenta (un script, un bucle, un pipe que
//! el hook no reescribe). La usa `unicorn hook post-tool`: el comando corrió crudo y Unicorn
//! solo decide cómo vuelve la salida a la IA.
//!
//! Interviene si entiende la salida: la mayoría de sus líneas son `archivo:línea:texto`
//! (`grep`, `rg`, `Select-String`) o una ruta por línea (`find`, `Get-ChildItem -Name`,
//! `% FullName`), y las rutas existen. Las demás líneas (encabezados del script, otra salida)
//! van tal cual, arriba. Según el tamaño (`output.after_trigger`):
//!
//! - **Entra casi entera:** solo reordena. Las mismas líneas, lo más relacionado primero y lo ya
//!   visto o de carpetas de dependencias al final; sin extractos ni recortes, que la harían
//!   perder resultados o pesar más.
//! - **Más grande:** la achica con los topes de una respuesta de Unicorn: oculta las carpetas de
//!   dependencias o de compilación, ordena por el tema (el patrón del comando y, en rutas, el
//!   último pedido del usuario si separa con claridad) o agrupa por carpeta. Lo omitido se
//!   cuenta y la salida completa queda guardada para leerla con `unicorn cat`.
//!
//! Ante la duda (texto sin estructura, tablas, rutas que no existen, nada que cambiar) devuelve
//! `None` y la IA recibe la salida original.
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{Duration, SystemTime};

use regex::Regex;

use super::analyze::{self, Intent};
use super::found::{Found, Hit, Output, tidy_path};
use super::page;
use super::{Paging, exclude};
use crate::config::Config;
use crate::memory::recent::{Kind, Recent};
use crate::tokenize::{fold, fold_tokens, is_stopword};
use crate::tokens::{chars_for, tokens_for};

/// Lo que corrió la IA y lo que devolvió.
pub struct Ran<'a> {
    pub command: &'a str,
    pub cwd: &'a Path,
    pub stdout: &'a str,
    /// El archivo donde el agente guardó la salida completa (Claude Code, con salidas grandes):
    /// el marcador apunta ahí y Unicorn no guarda otra copia.
    pub full: Option<&'a Path>,
    /// Historial de la conversación (Claude Code), para saber qué pidió el usuario.
    pub transcript: Option<&'a Path>,
}

/// Una salida reordenada o achicada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reduced {
    pub text: String,
    pub level: Level,
    pub tokens_before: usize,
    pub tokens_after: usize,
}

/// Qué tuvo que hacer Unicorn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// Solo cambió el orden: entraba casi entera.
    Reordered,
    /// Solo ocultó dependencias y salida de compilación.
    Noise,
    /// Agrupó las rutas por carpeta.
    Grouped,
    /// Ordenó por el tema.
    Ranked,
}

/// Fracción mínima de líneas con la forma esperada. Con menos, la salida es sobre todo algo que
/// Unicorn no entiende (tablas, logs) y no se toca; con más, el resto va tal cual.
const SHAPE_SHARE: f32 = 0.6;
/// Con menos coincidencias o rutas no hay nada que ordenar.
const MIN_ROWS: usize = 5;
/// Al achicar, las líneas sin forma pueden ocupar hasta esta fracción del tope; si ocupan más,
/// achicar sería recortar sobre todo lo que se ordena y se deja la salida original.
const REST_MAX_SHARE: f32 = 0.5;
/// Líneas de la muestra que decide la forma.
const SHAPE_SAMPLE: usize = 200;
/// Rutas que se comprueban en disco (repartidas en la salida) y fracción que tiene que existir.
const PATH_SAMPLE: usize = 30;
const EXIST_SHARE: f32 = 0.5;
/// El tema ordena rutas solo si separa: coinciden algunas, no casi todas.
const TOPIC_MAX_SHARE: f32 = 0.6;
/// Palabras del pedido del usuario que se usan como tema.
const TOPIC_WORDS: usize = 8;
/// Carpetas mostradas al agrupar por cada 1000 tokens de presupuesto (una línea de carpeta con
/// sus ejemplos ronda los 30 tokens).
const GROUPS_PER_1000: usize = 30;
/// Nombres de ejemplo por carpeta al agrupar; con un techo masivo, más.
const EXAMPLES: usize = 3;
const EXAMPLES_MASSIVE: usize = 5;
/// Salidas completas guardadas: se borran a las 24 h.
const KEEP_FULL: Duration = Duration::from_secs(24 * 60 * 60);

/// Carpetas de dependencias, de compilación o de herramientas: casi nunca son lo que se busca y
/// llenan la salida.
const NOISE_DIRS: &[&str] = &[
    "node_modules",
    ".git",
    "target",
    "__pycache__",
    ".venv",
    "venv",
    ".next",
    ".cache",
    ".gradle",
    "bower_components",
];

/// Reordena o achica la salida de `ran` si se entiende; `None` si debe llegar tal cual. Al
/// achicar guarda la salida completa en `<carpeta de usuario>/after`.
pub fn reduce(ran: &Ran) -> Option<Reduced> {
    let config = Config::load(ran.cwd).ok()?;
    let store = crate::index::user_dir()?.join("after");
    let topic = ran
        .transcript
        .and_then(crate::memory::sessions::last_user_text)
        .map(|text| topic_words(&text))
        .unwrap_or_default();
    let recent = Recent::load(ran.cwd, config.memory.recent_secs);
    reduce_with(ran, &config, &store, &topic, recent)
}

/// [`reduce`] con la configuración, la carpeta de salidas completas, el tema y la memoria corta
/// ya resueltos.
fn reduce_with(
    ran: &Ran,
    config: &Config,
    store: &Path,
    topic: &[String],
    mut recent: Recent,
) -> Option<Reduced> {
    if runs_unicorn(ran.command) {
        return None;
    }
    let lines: Vec<&str> = ran.stdout.lines().collect();
    let shaped = shape(&lines, ran.cwd, &named_dirs(ran.command, ran.cwd))?;
    if shaped.rows.len() < MIN_ROWS {
        return None;
    }
    let job = Job {
        ran,
        config,
        patterns: command_patterns(ran.command),
        topic,
        tokens_before: tokens_for(ran.stdout.chars().count()),
    };
    let page = match config.output.after_budget(job.tokens_before) {
        None => reorder(&job, &shaped, &recent)?,
        Some(budget) => shrink(&job, shaped, &lines, &recent, store, budget)?,
    };
    recent.remember(Kind::Shown, &page.shown);
    recent.save();
    Some(Reduced {
        tokens_after: tokens_for(page.text.chars().count()),
        text: page.text,
        level: page.level,
        tokens_before: job.tokens_before,
    })
}

/// Lo que comparten reordenar y achicar.
struct Job<'a> {
    ran: &'a Ran<'a>,
    config: &'a Config,
    /// Patrones del comando: el tema de las coincidencias.
    patterns: Vec<String>,
    /// Palabras del último pedido del usuario: el tema de las rutas, si separa.
    topic: &'a [String],
    tokens_before: usize,
}

/// La salida nueva y las rutas que quedaron a la vista (para la memoria corta).
struct Page {
    text: String,
    level: Level,
    shown: Vec<String>,
}

/// Las mismas líneas en otro orden: archivos por relevancia (las líneas de un archivo, juntas y
/// en su orden), y al final lo que este agente ya vio y lo de carpetas de dependencias. `None`
/// si el orden no cambia.
fn reorder(job: &Job, shaped: &Shaped, recent: &Recent) -> Option<Page> {
    let mut files = shaped.rows_by_file();
    let ranked = ranked_paths(job, &shaped.out.found);
    let rank = |path: &str| ranked.iter().position(|r| r == path).unwrap_or(usize::MAX);
    let last = |path: &str| noise_dir(path).is_some() || recent.age(Kind::Shown, path).is_some();
    // estable: lo que no rankea queda en el orden de la salida
    files.sort_by_key(|(path, _)| (last(path), rank(path)));
    let rows: Vec<&str> = files
        .iter()
        .flat_map(|(_, rows)| rows.iter().copied())
        .collect();
    if rows == shaped.rows {
        return None;
    }
    let mut text = format!(
        "-- {} reordered by unicorn: most related first, nothing omitted\n",
        shaped.form.count(rows.len())
    );
    text.push_str(&rest_block(&shaped.rest));
    push_lines(&mut text, &rows);
    Some(Page {
        text,
        level: Level::Reordered,
        shown: files.iter().map(|(path, _)| path.to_string()).collect(),
    })
}

/// Las rutas de `found` de la más a la menos relacionada: las coincidencias rankeadas como en
/// `unicorn rg`, las rutas por el tema si separa. Vacío si no hay con qué ordenar.
fn ranked_paths(job: &Job, found: &Found) -> Vec<String> {
    match found {
        Found::Lines(hits) => {
            let intent = hits_intent(&job.patterns, job.config);
            analyze::rank_lines(hits, &intent, job.ran.cwd)
                .units
                .into_iter()
                .map(|u| u.path)
                .collect()
        }
        Found::Files(paths) => by_topic(paths, &job.patterns, job.topic).unwrap_or_default(),
        _ => vec![],
    }
}

/// La salida achicada a `budget` tokens con los topes de una respuesta de Unicorn. Las líneas
/// sin forma van tal cual y ocupan parte del tope. `None` si no cabe o no ahorra.
fn shrink(
    job: &Job,
    mut shaped: Shaped,
    lines: &[&str],
    recent: &Recent,
    store: &Path,
    budget: usize,
) -> Option<Page> {
    let (ran, config) = (job.ran, job.config);
    let rest = rest_block(&shaped.rest);
    // las líneas sin forma no se recortan: si ocupan mucho, achicar sería recortar lo ordenado
    let rest_tokens = tokens_for(rest.chars().count());
    if rest_tokens as f32 > budget as f32 * REST_MAX_SHARE {
        return None;
    }
    let form = shaped.form;
    let out = &mut shaped.out;
    let hidden = hide_noise(out);
    exclude::apply(out, &config.search.exclude, ran.cwd);
    // lo que este agente ya vio hace poco sale: si repite, es porque no le alcanzó
    let (left, age) = drop_shown(out, recent);
    let roomy = with_budget(config, budget - rest_tokens);
    let page = (age.is_none() || left > 0)
        .then(|| page_of(out, &job.patterns, job.topic, ran.cwd, &roomy, hidden > 0))
        .flatten();
    let (body, level) = match (page, age) {
        (Some((body, level)), None) => (rest + &body, level),
        (Some((body, level)), Some(age)) => {
            let note = format!(
                "-- already shown {}; showing the {} not shown then\n",
                page::ago(age),
                form.count(left)
            );
            (rest + &note + &body, level)
        }
        // todo ya visto: la salida tal cual, que ya trae sus otras líneas
        (None, Some(age)) => as_is(lines, form, budget, age)?,
        (None, None) => return None,
    };
    let (full, stored) = match ran.full {
        Some(path) => (path.to_path_buf(), false),
        None => (store_full(store, ran.stdout)?, true),
    };
    let header = format!(
        "-- {} reduced by unicorn (~{} tokens); full output: unicorn cat {}\n",
        form.count(lines.len()),
        job.tokens_before,
        quote(&format!(
            "{}:1-200",
            full.to_string_lossy().replace('\\', "/")
        ))
    );
    let text = header + &body;
    // nunca más pesada que la original
    if tokens_for(text.chars().count()) >= job.tokens_before {
        if stored {
            let _ = std::fs::remove_file(&full);
        }
        return None;
    }
    Some(Page {
        shown: shown_paths(&shaped.out, &body),
        text,
        level,
    })
}

/// Las líneas sin forma, tal cual y en su orden, con un aviso; vacío si no hay.
fn rest_block(rest: &[&str]) -> String {
    if rest.is_empty() {
        return String::new();
    }
    let mut text = format!(
        "-- {} of other output, as is:\n",
        page::plural(rest.len(), "line", "lines")
    );
    push_lines(&mut text, rest);
    text.push_str("-- the rest, most related first:\n");
    text
}

/// Agrega cada línea a `text`, con su salto.
fn push_lines(text: &mut String, lines: &[&str]) {
    for line in lines {
        text.push_str(line);
        text.push('\n');
    }
}

/// La página de la salida: coincidencias ordenadas como en `unicorn rg`, o rutas.
fn page_of(
    out: &Output,
    patterns: &[String],
    topic: &[String],
    cwd: &Path,
    config: &Config,
    hid_noise: bool,
) -> Option<(String, Level)> {
    Some(match &out.found {
        Found::Lines(hits) => (hits_page(out, hits, patterns, cwd, config), Level::Ranked),
        Found::Files(paths) => paths_page(out, paths, patterns, topic, config, hid_noise),
        _ => return None,
    })
}

/// `config` con `budget` tokens de salida; el nivel 1 y los resultados con contenido crecen en
/// la misma proporción.
fn with_budget(config: &Config, budget: usize) -> Config {
    let mut c = config.clone();
    let o = &mut c.output;
    let scale = budget as f32 / o.total_tokens.max(1) as f32;
    o.content_tokens = (o.content_tokens as f32 * scale).round() as usize;
    o.max_candidates = (o.max_candidates as f32 * scale).ceil() as usize;
    o.total_tokens = budget;
    c
}

/// La IA ya vio todo lo que se podía mostrar y volvió a pedirlo: la salida tal cual, desde el
/// principio, hasta el techo.
fn as_is(lines: &[&str], form: Form, budget: usize, age: u64) -> Option<(String, Level)> {
    let mut text = format!(
        "-- all already shown {}: the output as is, up to the limit\n",
        page::ago(age)
    );
    let room = chars_for(budget);
    let mut shown = 0;
    for line in lines {
        if text.chars().count() + line.chars().count() + 1 > room {
            break;
        }
        text.push_str(line);
        text.push('\n');
        shown += 1;
    }
    if shown == 0 {
        return None;
    }
    if shown < lines.len() {
        text.push_str(&format!("-- {} more\n", form.count(lines.len() - shown)));
    }
    Some((text, Level::Noise))
}

/// Saca de `out` lo que este agente ya vio; devuelve cuánto queda y hace cuánto se vio lo más
/// reciente de lo sacado (`None` si no se sacó nada).
fn drop_shown(out: &mut Output, recent: &Recent) -> (usize, Option<u64>) {
    let mut youngest: Option<u64> = None;
    let mut unseen = |path: &str| match recent.age(Kind::Shown, path) {
        Some(age) => {
            youngest = Some(youngest.map_or(age, |y| y.min(age)));
            false
        }
        None => true,
    };
    let left = match &mut out.found {
        Found::Lines(hits) => {
            hits.retain(|h| unseen(&h.path));
            hits.len()
        }
        Found::Files(paths) => {
            paths.retain(|p| unseen(p));
            paths.len()
        }
        _ => 0,
    };
    (left, youngest)
}

/// Las rutas que quedaron a la vista en `body`: enteras o como ejemplo de su carpeta
/// (`src/a/ (12): x.rs, y.rs, …`). De las coincidencias cuenta el archivo.
fn shown_paths(out: &Output, body: &str) -> Vec<String> {
    let groups: Vec<(&str, Vec<&str>)> = body
        .lines()
        .filter_map(|l| {
            let (dir, rest) = l.split_once("/ (")?;
            let (_, names) = rest.split_once("): ")?;
            Some((dir, names.split(", ").collect()))
        })
        .collect();
    let in_group = |path: &str| {
        let (dir, name) = path.rsplit_once('/').unwrap_or((".", path));
        groups.iter().any(|(d, names)| {
            (*d == dir || dir.starts_with(&format!("{d}/"))) && names.contains(&name)
        })
    };
    let mut paths: Vec<String> = match &out.found {
        Found::Lines(hits) => hits
            .iter()
            .filter(|h| body.contains(h.path.as_str()))
            .map(|h| h.path.clone())
            .collect(),
        Found::Files(paths) => paths
            .iter()
            .filter(|p| body.contains(p.as_str()) || in_group(p))
            .cloned()
            .collect(),
        _ => vec![],
    };
    paths.sort();
    paths.dedup();
    paths
}

/// El comando ya pasó por Unicorn (lo reescribió el hook o la IA lo escribió así): su salida ya
/// está achicada.
fn runs_unicorn(command: &str) -> bool {
    static RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"(?i)(?:^|[;&|(\s/\\"'])unicorn(?:\.exe)?["']?\s"#).unwrap());
    RE.is_match(command)
}

/// Carpetas que nombra el comando (`Get-ChildItem crates -Recurse -Name` da rutas relativas a
/// `crates`): se prueban si las rutas no existen desde la carpeta de trabajo.
fn named_dirs(command: &str, cwd: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = vec![];
    for word in command.split(|c: char| c.is_whitespace() || ",;|(){}'\"".contains(c)) {
        let word = word.trim_end_matches(['/', '\\']);
        if word.is_empty() || word == "." || word.starts_with(['-', '$']) {
            continue;
        }
        let dir = cwd.join(word);
        if dir.is_dir() && !out.contains(&dir) {
            out.push(dir);
        }
        if out.len() == 5 {
            break;
        }
    }
    out
}

/// Una salida leída: lo que tiene forma y el resto.
struct Shaped<'a> {
    /// Coincidencias o rutas, relativas a la carpeta de trabajo.
    out: Output,
    form: Form,
    /// La línea original de cada coincidencia o ruta de `out`, en el mismo orden.
    rows: Vec<&'a str>,
    /// Las líneas sin forma (encabezados del script, otra salida), en su orden.
    rest: Vec<&'a str>,
}

impl<'a> Shaped<'a> {
    /// Cada archivo, en el orden en que aparece, con sus líneas de [`rows`](Shaped::rows).
    fn rows_by_file(&self) -> Vec<(&str, Vec<&'a str>)> {
        let paths: Vec<&str> = match &self.out.found {
            Found::Lines(hits) => hits.iter().map(|h| h.path.as_str()).collect(),
            Found::Files(paths) => paths.iter().map(String::as_str).collect(),
            _ => vec![],
        };
        let mut files: Vec<(&str, Vec<&'a str>)> = vec![];
        for (path, &row) in paths.into_iter().zip(&self.rows) {
            match files.iter_mut().find(|(p, _)| *p == path) {
                Some((_, rows)) => rows.push(row),
                None => files.push((path, vec![row])),
            }
        }
        files
    }
}

/// La forma de lo que Unicorn entiende de la salida.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    /// `archivo:línea:texto`.
    Lines,
    /// Una ruta por línea.
    Paths,
}

impl Form {
    /// `n` líneas o rutas, en singular o plural.
    fn count(self, n: usize) -> String {
        match self {
            Form::Lines => page::plural(n, "line", "lines"),
            Form::Paths => page::plural(n, "path", "paths"),
        }
    }
}

/// Lee la salida como coincidencias o como rutas; `None` si no tiene una de esas formas o sus
/// rutas no existen (ni desde `cwd` ni desde una carpeta que nombra el comando). Las rutas quedan
/// relativas a `cwd`.
fn shape<'a>(lines: &[&'a str], cwd: &Path, named: &[PathBuf]) -> Option<Shaped<'a>> {
    let rows: Vec<&str> = lines
        .iter()
        .map(|l| l.trim_end_matches(['\r', '\0']))
        .filter(|l| !l.trim().is_empty() && *l != "--")
        .collect();
    if rows.is_empty() {
        return None;
    }
    let bases: Vec<&Path> = std::iter::once(cwd)
        .chain(named.iter().map(PathBuf::as_path))
        .collect();
    if let Some((hits, shaped, rest)) = split_rows(&rows, |l| parse_hit(l, cwd)) {
        let paths: Vec<&str> = hits.iter().map(|h| h.path.as_str()).collect();
        let base = bases.iter().find(|b| exist(&paths, b))?;
        let hits = hits
            .into_iter()
            .map(|h| Hit {
                path: rebase(&h.path, base, cwd),
                ..h
            })
            .collect();
        return Some(Shaped {
            out: Output::new(Found::Lines(hits), "command"),
            form: Form::Lines,
            rows: shaped,
            rest,
        });
    }
    let path = |l: &str| looks_like_path(l).then(|| tidy_path(l.trim(), cwd));
    let (paths, shaped, rest) = split_rows(&rows, path)?;
    let refs: Vec<&str> = paths.iter().map(String::as_str).collect();
    let base = bases.iter().find(|b| exist(&refs, b))?;
    let paths = paths.iter().map(|p| rebase(p, base, cwd)).collect();
    Some(Shaped {
        out: Output::new(Found::Files(paths), "command"),
        form: Form::Paths,
        rows: shaped,
        rest,
    })
}

/// Lo entendido, sus líneas y las demás.
type Split<'a, T> = (Vec<T>, Vec<&'a str>, Vec<&'a str>);

/// Lo que `parse` entiende de `rows`, si entiende al menos [`SHAPE_SHARE`]. Se decide primero con
/// una muestra repartida: una salida de megas que no tiene la forma no se recorre entera.
fn split_rows<'a, T>(rows: &[&'a str], parse: impl Fn(&str) -> Option<T>) -> Option<Split<'a, T>> {
    let enough = |n: usize, of: usize| n as f32 >= of as f32 * SHAPE_SHARE;
    let step = (rows.len() / SHAPE_SAMPLE).max(1);
    let sample: Vec<&str> = rows.iter().step_by(step).copied().collect();
    let sampled = sample.iter().filter(|l| parse(l).is_some()).count();
    if !enough(sampled, sample.len()) {
        return None;
    }
    let (mut items, mut shaped, mut rest) = (vec![], vec![], vec![]);
    for &row in rows {
        match parse(row) {
            Some(item) => {
                items.push(item);
                shaped.push(row);
            }
            None => rest.push(row),
        }
    }
    enough(items.len(), rows.len()).then_some((items, shaped, rest))
}

/// `path` (relativa a `base`) relativa a `cwd`.
fn rebase(path: &str, base: &Path, cwd: &Path) -> String {
    if base == cwd || Path::new(path).is_absolute() {
        return path.to_owned();
    }
    tidy_path(&base.join(path).to_string_lossy(), cwd)
}

/// `ruta:línea:texto` (o `ruta:línea-texto`, contexto), con la letra de unidad de Windows.
fn parse_hit(line: &str, cwd: &Path) -> Option<Hit> {
    static RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^((?:[A-Za-z]:[\\/])?[^:\t]+?):(\d+)([:-])(.*)$").unwrap());
    let c = RE.captures(line)?;
    let path = c.get(1)?.as_str();
    if path.trim() != path || !(path.contains('.') || path.contains('/') || path.contains('\\')) {
        return None;
    }
    Some(Hit {
        path: tidy_path(path, cwd),
        line: c.get(2)?.as_str().parse().ok()?,
        text: c.get(4)?.as_str().to_owned(),
        context: c.get(3)?.as_str() == "-",
    })
}

/// Una línea que puede ser una ruta: sin tabuladores ni marcas de tabla o de encabezado, con una
/// carpeta o una extensión.
fn looks_like_path(line: &str) -> bool {
    let l = line.trim();
    !l.is_empty()
        && l.chars().count() <= 400
        && !l.contains('\t')
        && !l.contains("  ")
        && !l.starts_with(['-', '=', '#', '>', '|', '['])
        && (l.contains('/') || l.contains('\\') || Path::new(l).extension().is_some())
}

/// La mayoría de una muestra repartida de rutas existe en disco: la salida habla de este
/// proyecto (y no de otra carpeta, por un `cd` previo, o de algo que no son rutas).
fn exist(paths: &[&str], cwd: &Path) -> bool {
    let mut seen: Vec<&str> = paths.to_vec();
    seen.dedup();
    let step = (seen.len() / PATH_SAMPLE).max(1);
    let sample: Vec<&str> = seen
        .iter()
        .step_by(step)
        .take(PATH_SAMPLE)
        .copied()
        .collect();
    let found = sample
        .iter()
        .filter(|p| crate::content::exists(&cwd.join(p.trim_end_matches('/'))))
        .count();
    !sample.is_empty() && found as f32 >= sample.len() as f32 * EXIST_SHARE
}

/// Saca las rutas bajo carpetas de ruido y deja un aviso por carpeta; devuelve cuántas sacó.
fn hide_noise(out: &mut Output) -> usize {
    let mut by_dir: BTreeMap<String, usize> = BTreeMap::new();
    let mut keep = |path: &str| match noise_dir(path) {
        Some(dir) => {
            *by_dir.entry(dir).or_default() += 1;
            false
        }
        None => true,
    };
    match &mut out.found {
        Found::Lines(hits) => hits.retain(|h| keep(&h.path)),
        Found::Files(files) => files.retain(|f| keep(f)),
        _ => {}
    }
    for (dir, n) in &by_dir {
        out.notes.push(format!(
            "-- omitted {} under {dir} (dependencies or build output)",
            page::plural(*n, "line", "lines")
        ));
    }
    by_dir.values().sum()
}

/// La carpeta de ruido que contiene `path` (`web/node_modules/`), si hay una.
fn noise_dir(path: &str) -> Option<String> {
    let parts: Vec<&str> = path.split(['/', '\\']).collect();
    let i = parts[..parts.len().saturating_sub(1)]
        .iter()
        .position(|p| NOISE_DIRS.contains(p))?;
    Some(format!("{}/", parts[..=i].join("/")))
}

/// Coincidencias ordenadas como en `unicorn rg`, con el patrón del comando como tema.
fn hits_page(
    out: &Output,
    hits: &[Hit],
    patterns: &[String],
    cwd: &Path,
    config: &Config,
) -> String {
    let intent = hits_intent(patterns, config);
    let paging = Paging {
        out,
        intent: &intent,
        cwd,
        config,
        after_run: true,
        recent: None,
        suggested: Default::default(),
    };
    paging.lines(hits).0
}

/// La intención para rankear coincidencias: el patrón del comando, como en `unicorn rg`.
fn hits_intent(patterns: &[String], config: &Config) -> Intent {
    let mut intent = Intent::new(patterns, &[], &[]);
    intent.fill = config.output.max_candidates;
    intent.search = config.search.clone();
    intent
}

/// Rutas: ordenadas por el tema si separa con claridad; si no, la lista tal cual si entra, o
/// agrupada por carpeta.
fn paths_page(
    out: &Output,
    paths: &[String],
    patterns: &[String],
    topic: &[String],
    config: &Config,
    hid_noise: bool,
) -> (String, Level) {
    let limits = &config.output;
    let budget = chars_for(limits.total_tokens);
    let notes = || {
        out.notes
            .iter()
            .map(|n| format!("{n}\n"))
            .collect::<String>()
    };
    if let Some(items) = by_topic(paths, patterns, topic) {
        let head = format!(
            "-- {} (most related first):",
            page::plural(paths.len(), "path", "paths")
        );
        let tally = super::strikes::Tally {
            status: super::strikes::Status::Ok,
            streak: 0,
            limit: u32::MAX,
        };
        let (text, _) = page::paths(out, &head, &items, None, limits, usize::MAX, &tally);
        return (text, Level::Ranked);
    }
    let listed: String = paths.iter().map(|p| format!("{p}\n")).collect();
    if hid_noise && listed.chars().count() <= budget {
        return (listed + &notes(), Level::Noise);
    }
    (
        grouped(paths, budget, limits.total_tokens) + &notes(),
        Level::Grouped,
    )
}

/// `paths` de la más a la menos relacionada con el tema, o `None` si el tema no las separa.
fn by_topic(paths: &[String], patterns: &[String], topic: &[String]) -> Option<Vec<String>> {
    let intent = separating_topic(paths, patterns, topic)?;
    let order = analyze::rank_paths(paths, &intent);
    Some(order.into_iter().map(|i| paths[i].clone()).collect())
}

/// La intención para ordenar rutas: el patrón del comando y las palabras del pedido, solo si
/// coinciden con algunas rutas y no con casi todas (si no, ordenar no separa nada).
fn separating_topic(paths: &[String], patterns: &[String], topic: &[String]) -> Option<Intent> {
    let pattern_words: Vec<String> = patterns
        .iter()
        .flat_map(|p| super::words::pattern_words(p))
        .collect();
    let words: Vec<String> = pattern_words.iter().chain(topic).cloned().collect();
    if words.is_empty() || paths.is_empty() {
        return None;
    }
    let matched = paths
        .iter()
        .filter(|p| {
            let p = fold(p);
            words.iter().any(|w| p.contains(w.as_str()))
        })
        .count();
    let share = matched as f32 / paths.len() as f32;
    (matched > 0 && share <= TOPIC_MAX_SHARE).then(|| Intent::new(patterns, topic, &[]))
}

/// Rutas agrupadas por carpeta, en el orden en que aparecen: `carpeta/ (N): a, b, c, …`. La
/// profundidad es la mayor que deja las carpetas que entran en `tokens`.
fn grouped(paths: &[String], budget: usize, tokens: usize) -> String {
    let max_groups = (GROUPS_PER_1000 * tokens / 1000).max(10);
    let examples = if tokens >= 2000 {
        EXAMPLES_MASSIVE
    } else {
        EXAMPLES
    };
    let key = |p: &str, depth: usize| -> String {
        let p = p.trim_end_matches('/');
        let parent: Vec<&str> = match p.rsplit_once('/') {
            Some((dir, _)) => dir.split('/').collect(),
            None => vec![],
        };
        if parent.is_empty() {
            ".".to_owned()
        } else {
            parent[..depth.min(parent.len())].join("/")
        }
    };
    let depth = (1..=6)
        .rev()
        .find(|&d| {
            paths
                .iter()
                .map(|p| key(p, d))
                .collect::<HashSet<_>>()
                .len()
                <= max_groups
        })
        .unwrap_or(1);
    let mut order: Vec<String> = vec![];
    let mut groups: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for p in paths {
        let k = key(p, depth);
        if !groups.contains_key(&k) {
            order.push(k.clone());
        }
        groups.entry(k).or_default().push(p);
    }
    let mut text = format!(
        "-- {} in {} (grouped by folder):\n",
        page::plural(paths.len(), "path", "paths"),
        page::plural(order.len(), "folder", "folders")
    );
    let mut shown = 0;
    for k in &order {
        let members = &groups[k];
        let names: Vec<&str> = members
            .iter()
            .take(examples)
            .map(|p| p.trim_end_matches('/').rsplit('/').next().unwrap_or(p))
            .collect();
        let more = if members.len() > examples {
            ", …"
        } else {
            ""
        };
        let line = format!("{k}/ ({}): {}{more}\n", members.len(), names.join(", "));
        if text.chars().count() + line.chars().count() > budget {
            break;
        }
        text.push_str(&line);
        shown += 1;
    }
    if shown < order.len() {
        text.push_str(&format!(
            "-- {} more\n",
            page::plural(order.len() - shown, "folder", "folders")
        ));
    }
    text
}

/// Patrones literales del comando: `-Pattern`, `-Filter`, `-Include`, `-like`, `-match`,
/// `-name` y el primer argumento de `rg`/`grep`/`findstr`. Solo ordenan: nunca excluyen.
fn command_patterns(command: &str) -> Vec<String> {
    static FLAG: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r#"(?i)-(?:pattern|filter|include|like|match|i?name|i?path)\s+(?:'([^']*)'|"([^"]*)"|([^\s;|)}]+))"#,
        )
        .unwrap()
    });
    static TOOL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r#"(?i)(?:^|[;|&({]\s*)(?:rg|grep|egrep|findstr|git\s+grep)(?:\s+-[\w-]+)*\s+(?:'([^']*)'|"([^"]*)"|([^\s;|)}-][^\s;|)}]*))"#,
        )
        .unwrap()
    });
    let mut out: Vec<String> = vec![];
    for re in [&*FLAG, &*TOOL] {
        for c in re.captures_iter(command) {
            if let Some(m) = c.get(1).or(c.get(2)).or(c.get(3))
                && !out.iter().any(|p| p == m.as_str())
            {
                out.push(m.as_str().to_owned());
            }
        }
    }
    out
}

/// Palabras con contenido del pedido del usuario: sin palabras vacías ni números sueltos.
fn topic_words(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for t in fold_tokens(text) {
        if t.chars().count() >= 4
            && !is_stopword(&t)
            && !t.chars().all(|c| c.is_ascii_digit())
            && !out.contains(&t)
        {
            out.push(t);
        }
        if out.len() == TOPIC_WORDS {
            break;
        }
    }
    out
}

/// Guarda la salida completa y borra las de más de un día; devuelve su ruta.
fn store_full(dir: &Path, stdout: &str) -> Option<PathBuf> {
    std::fs::create_dir_all(dir).ok()?;
    let now = SystemTime::now();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let old = entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|m| now.duration_since(m).ok())
                .is_some_and(|age| age > KEEP_FULL);
            if old {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    let stamp = now
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let path = dir.join(format!("{stamp}.txt"));
    std::fs::write(&path, stdout).ok()?;
    Some(path)
}

/// Entre comillas simples si hace falta (valen igual en bash y en PowerShell).
fn quote(s: &str) -> String {
    if s.chars()
        .all(|c| c.is_alphanumeric() || "-_./:".contains(c))
    {
        s.to_owned()
    } else {
        format!("'{s}'")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un proyecto temporal con los archivos dados y la carpeta de salidas completas.
    struct Project {
        dir: PathBuf,
    }

    impl Drop for Project {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn temp_dir() -> PathBuf {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("unicorn-after-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    impl Project {
        fn new(files: &[String]) -> Self {
            let dir = temp_dir();
            for f in files {
                let path = dir.join(f);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, "fn main() {}\n").unwrap();
            }
            Project { dir }
        }

        fn cwd(&self) -> &Path {
            &self.dir
        }

        fn store(&self) -> PathBuf {
            self.dir.join("_after")
        }

        /// La memoria corta de un agente fijo, a `secs` segundos del comienzo.
        fn recent(&self, agent: &str, secs: u64) -> Recent {
            let file = self.dir.join("_recent.json");
            Recent::load_in(&file, self.cwd(), agent, 120, 1_000 + secs)
        }

        fn reduce(&self, command: &str, stdout: &str, topic: &[&str]) -> Option<Reduced> {
            let ran = Ran {
                command,
                cwd: self.cwd(),
                stdout,
                full: None,
                transcript: None,
            };
            let topic: Vec<String> = topic.iter().map(|s| s.to_string()).collect();
            reduce_with(
                &ran,
                &Config::default(),
                &self.store(),
                &topic,
                self.recent("other", 0),
            )
        }
    }

    fn many(prefix: &str, n: usize) -> Vec<String> {
        (0..n).map(|i| format!("{prefix}/file_{i:04}.rs")).collect()
    }

    #[test]
    fn small_output_and_unicorn_commands_are_left_alone() {
        let files = many("src", 20);
        let p = Project::new(&files);
        assert!(
            p.reduce("Get-ChildItem -Recurse -Name", &files.join("\n"), &[])
                .is_none()
        );
        let big = many("src", 3000).join("\n");
        assert!(p.reduce("unicorn find src", &big, &[]).is_none());
        assert!(p.reduce("C:/Users/x/unicorn.exe rg a", &big, &[]).is_none());
    }

    #[test]
    fn a_small_output_is_only_reordered() {
        let mut files = vec!["web/node_modules/pkg/a.js".to_owned()];
        files.extend(many("src", 20));
        files.push("src/opencode/config.rs".into());
        let p = Project::new(&files);
        let out = p
            .reduce(
                "Get-ChildItem -Recurse -Name",
                &files.join("\n"),
                &["opencode"],
            )
            .unwrap();
        assert_eq!(out.level, Level::Reordered);
        let lines: Vec<&str> = out.text.lines().collect();
        assert_eq!(
            lines[0],
            "-- 22 paths reordered by unicorn: most related first, nothing omitted"
        );
        // lo relacionado primero, las dependencias al final, nada afuera ni guardado aparte
        assert_eq!(lines[1], "src/opencode/config.rs");
        assert_eq!(lines[22], "web/node_modules/pkg/a.js");
        assert_eq!(lines.len(), 23);
        assert!(!p.store().exists());
    }

    #[test]
    fn reordering_keeps_each_file_together_and_moves_what_was_seen_last() {
        let files = many("src", 6);
        let p = Project::new(&files);
        let stdout: String = (1..=2)
            .flat_map(|n| {
                files
                    .iter()
                    .map(move |f| format!("{f}:{n}:let a = decode({n});\n"))
            })
            .collect();
        let mut recent = p.recent("a", 0);
        recent.remember(Kind::Shown, &[files[0].clone()]);
        recent.save();
        let ran = Ran {
            command: "grep -rn decode .",
            cwd: p.cwd(),
            stdout: &stdout,
            full: None,
            transcript: None,
        };
        let out = reduce_with(&ran, &Config::default(), &p.store(), &[], p.recent("a", 5)).unwrap();
        assert_eq!(out.level, Level::Reordered);
        let rows: Vec<&str> = out.text.lines().skip(1).collect();
        assert_eq!(rows.len(), 12);
        let order: Vec<&str> = rows.iter().map(|r| r.split(':').next().unwrap()).collect();
        for pair in order.chunks(2) {
            assert_eq!(pair[0], pair[1], "{}", out.text);
        }
        assert_eq!(order[11], files[0], "{}", out.text);
        assert!(rows[10].ends_with("decode(1);") && rows[11].ends_with("decode(2);"));
    }

    #[test]
    fn a_mixed_output_keeps_its_other_lines_on_top() {
        let files = many("src", 300);
        let p = Project::new(&files);
        let mut stdout = String::from("== searching decode\nfound in:\n");
        for f in &files {
            for n in 1..=4 {
                stdout.push_str(&format!("{f}:{n}:    let value = decode(input, {n});\n"));
            }
        }
        let out = p.reduce("python scan.py decode", &stdout, &[]).unwrap();
        assert_eq!(out.level, Level::Ranked);
        assert!(
            out.text
                .contains("-- 2 lines of other output, as is:\n== searching decode\nfound in:\n"),
            "{}",
            out.text
        );
        assert!(out.text.contains("-- high relevance"), "{}", out.text);
        // pequeña: las otras líneas arriba y el resto, reordenado
        let small: String = stdout.lines().take(12).map(|l| format!("{l}\n")).collect();
        let mut recent = p.recent("b", 0);
        recent.remember(Kind::Shown, &[files[0].clone()]);
        recent.save();
        let ran = Ran {
            command: "python scan.py decode",
            cwd: p.cwd(),
            stdout: &small,
            full: None,
            transcript: None,
        };
        let out = reduce_with(&ran, &Config::default(), &p.store(), &[], p.recent("b", 5)).unwrap();
        assert_eq!(out.level, Level::Reordered);
        assert!(
            out.text
                .contains("== searching decode\nfound in:\n-- the rest")
        );
    }

    #[test]
    fn mostly_text_is_left_alone_and_a_medium_output_is_reduced() {
        let files = many("src", 400);
        let p = Project::new(&files);
        let mut mostly_text = String::new();
        for (i, f) in files.iter().take(10).enumerate() {
            mostly_text.push_str(&format!("{f}:1:decode\nstep {i} done\nstep {i} checked\n"));
        }
        assert!(p.reduce("python scan.py", &mostly_text, &[]).is_none());
        // ~1700 tokens: pasa de 1,2 × el tope y se achica con los topes de siempre
        let out = p
            .reduce("Get-ChildItem -Recurse -Name", &files.join("\n"), &[])
            .unwrap();
        assert_eq!(out.level, Level::Grouped);
        assert!(out.tokens_after < out.tokens_before);
    }

    #[test]
    fn text_without_structure_or_missing_paths_is_left_alone() {
        let p = Project::new(&many("src", 5));
        let text: String = (0..3000)
            .map(|i| format!("log line {i}: something happened\n"))
            .collect();
        assert!(p.reduce("cargo build", &text, &[]).is_none());
        // rutas de otra carpeta: no se pueden verificar
        let elsewhere = many("other", 3000).join("\n");
        assert!(p.reduce("find ../x", &elsewhere, &[]).is_none());
        // el script del explore: encabezados propios y tablas
        let mut table = String::new();
        for i in 0..800 {
            table.push_str(&format!("== C:\\Users\\x\\.config\\app{i}\nMode  Name   Length\n----  ----   ------\n-a--- a.json 120\n"));
        }
        assert!(
            p.reduce("foreach($p in $c){ Get-ChildItem $p }", &table, &[])
                .is_none()
        );
    }

    #[test]
    fn noise_folders_are_counted_and_the_rest_listed() {
        let mut files = many("src", 40);
        files.extend(many("web/node_modules/pkg", 3000));
        let p = Project::new(&files);
        let out = p.reduce("find . -type f", &files.join("\n"), &[]).unwrap();
        assert_eq!(out.level, Level::Noise);
        assert!(out.text.contains("src/file_0000.rs"), "{}", out.text);
        assert!(
            out.text
                .contains("-- omitted 3000 lines under web/node_modules/")
        );
        assert!(!out.text.contains("pkg/file_0001.rs"));
        assert!(out.tokens_after * 3 < out.tokens_before);
    }

    #[test]
    fn many_paths_without_topic_are_grouped_by_folder() {
        let mut files = many("src/a", 1000);
        files.extend(many("src/b", 1000));
        files.extend(many("docs", 500));
        let p = Project::new(&files);
        let out = p
            .reduce("Get-ChildItem -Recurse -Name", &files.join("\n"), &[])
            .unwrap();
        assert_eq!(out.level, Level::Grouped);
        assert!(
            out.text
                .contains("-- 2500 paths in 3 folders (grouped by folder):"),
            "{}",
            out.text
        );
        assert!(out.text.contains(
            "src/a/ (1000): file_0000.rs, file_0001.rs, file_0002.rs, file_0003.rs, file_0004.rs, …"
        ));
        assert!(out.text.contains("docs/ (500)"));
    }

    #[test]
    fn paths_relative_to_a_folder_named_in_the_command_are_rebased() {
        let files = many("crates/core", 2500);
        let p = Project::new(&files);
        let relative: Vec<String> = files
            .iter()
            .map(|f| f.trim_start_matches("crates/").to_owned())
            .collect();
        let out = p
            .reduce(
                "Get-ChildItem crates -Recurse -Name",
                &relative.join("\n"),
                &[],
            )
            .unwrap();
        assert!(out.text.contains("crates/core/ (2500)"), "{}", out.text);
        // sin la carpeta en el comando no se puede verificar: queda igual
        assert!(
            p.reduce("Get-ChildItem -Recurse -Name", &relative.join("\n"), &[])
                .is_none()
        );
    }

    #[test]
    fn a_separating_topic_puts_related_paths_first() {
        let mut files = many("src", 2000);
        files.push("src/opencode/config.rs".into());
        files.push("docs/opencode.md".into());
        let p = Project::new(&files);
        let out = p
            .reduce("ls -R", &files.join("\n"), &["opencode", "carpetas"])
            .unwrap();
        assert_eq!(out.level, Level::Ranked);
        let body: Vec<&str> = out.text.lines().collect();
        assert!(body[2].contains("opencode"), "{}", out.text);
        assert!(body[3].contains("opencode"), "{}", out.text);
        // un tema que coincide con casi todo no separa: se agrupa
        let out = p.reduce("ls -R", &files.join("\n"), &["file"]).unwrap();
        assert_eq!(out.level, Level::Grouped);
    }

    #[test]
    fn hits_are_ranked_like_unicorn_rg_and_the_full_output_is_kept() {
        let files = many("src", 300);
        let p = Project::new(&files);
        let stdout: String = files
            .iter()
            .flat_map(|f| {
                (1..=4).map(move |n| format!("{f}:{n}:    let value = decode(input, {n});\n"))
            })
            .collect();
        let out = p
            .reduce(
                "Get-ChildItem -Recurse | Select-String -Pattern decode",
                &stdout,
                &[],
            )
            .unwrap();
        assert_eq!(out.level, Level::Ranked);
        assert!(out.text.contains("-- high relevance"), "{}", out.text);
        let first = out.text.lines().next().unwrap();
        assert!(
            first.starts_with("-- 1200 lines reduced by unicorn"),
            "{first}"
        );
        let stored: Vec<_> = std::fs::read_dir(p.store())
            .unwrap()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "txt"))
            .collect();
        assert_eq!(stored.len(), 1);
        assert_eq!(std::fs::read_to_string(stored[0].path()).unwrap(), stdout);
        assert!(first.contains(":1-200"), "{first}");
    }

    #[test]
    fn a_massive_output_gets_more_room_and_a_medium_one_the_usual() {
        // ~3k tokens: el tope normal
        let files = many("src", 500);
        let p = Project::new(&files);
        let medium = p
            .reduce("ls -R", &files.join("\n"), &["file_0007"])
            .unwrap();
        // la lista lleva su propio conteo de tokens: queda cerca del tope, no exacta
        // ~25k tokens: hasta 2,5 × el tope
        let files = many("src/deep/folder", 4000);
        let p = Project::new(&files);
        let massive = p
            .reduce("ls -R", &files.join("\n"), &["file_0007"])
            .unwrap();
        assert!(
            medium.tokens_after < 1400 && massive.tokens_after >= medium.tokens_after * 3 / 2,
            "{} {}",
            medium.tokens_after,
            massive.tokens_after
        );
        assert!(massive.tokens_after <= 2700, "{}", massive.tokens_after);
    }

    #[test]
    fn the_agents_own_full_output_file_is_the_marker() {
        let files = many("src", 3000);
        let p = Project::new(&files);
        let agent_file = p.cwd().join("tool-results").join("abc.txt");
        let stdout = files.join("\n");
        let ran = Ran {
            command: "ls -R",
            cwd: p.cwd(),
            stdout: &stdout,
            full: Some(&agent_file),
            transcript: None,
        };
        let out = reduce_with(&ran, &Config::default(), &p.store(), &[], p.recent("a", 0)).unwrap();
        let first = out.text.lines().next().unwrap();
        assert!(first.contains("tool-results/abc.txt:1-200"), "{first}");
        // la carpeta de salidas completas ni se crea
        let copies = std::fs::read_dir(p.store())
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "txt"))
            .count();
        assert_eq!(copies, 0);
    }

    #[test]
    fn what_the_agent_already_saw_leaves_the_next_output() {
        let mut files = many("src/a", 1500);
        files.extend(many("src/b", 1500));
        let p = Project::new(&files);
        let stdout = files.join("\n");
        let run = |agent: &str, secs: u64, stdout: &str| {
            let ran = Ran {
                command: "Get-ChildItem -Recurse -Name",
                cwd: p.cwd(),
                stdout,
                full: None,
                transcript: None,
            };
            reduce_with(
                &ran,
                &Config::default(),
                &p.store(),
                &[],
                p.recent(agent, secs),
            )
            .unwrap()
        };
        let first = run("a", 0, &stdout);
        assert!(first.text.contains("file_0000.rs"), "{}", first.text);
        // otro comando del mismo agente dentro de la ventana: lo no visto
        let only_a: String = many("src/a", 1500).join("\n");
        let second = run("a", 40, &only_a);
        assert!(
            second
                .text
                .contains("-- already shown 40 s ago; showing the 1495 paths not shown then"),
            "{}",
            second.text
        );
        assert!(!second.text.contains("file_0000.rs"), "{}", second.text);
        // otro agente: la página de siempre
        let other = run("b", 41, &stdout);
        assert!(!other.text.contains("already shown"), "{}", other.text);
        assert!(other.text.contains("file_0000.rs"), "{}", other.text);
        // pasada la ventana, es un pedido nuevo
        let later = run("a", 40 + 121, &stdout);
        assert!(!later.text.contains("already shown"), "{}", later.text);
    }

    #[test]
    fn when_the_agent_saw_everything_the_output_goes_as_is() {
        let files = many("src", 1500);
        let p = Project::new(&files);
        let stdout = files.join("\n");
        let ran = Ran {
            command: "ls -R",
            cwd: p.cwd(),
            stdout: &stdout,
            full: None,
            transcript: None,
        };
        let mut recent = p.recent("a", 0);
        recent.remember(Kind::Shown, &files);
        recent.save();
        let out = reduce_with(&ran, &Config::default(), &p.store(), &[], p.recent("a", 5)).unwrap();
        assert!(
            out.text
                .contains("-- all already shown 5 s ago: the output as is, up to the limit"),
            "{}",
            out.text
        );
        assert!(out.text.contains("src/file_0000.rs\n"), "{}", out.text);
    }

    #[test]
    fn patterns_come_from_the_command() {
        assert_eq!(
            command_patterns(
                "Get-ChildItem -Recurse -Filter '*config*' | Select-String -Pattern \"api key\""
            ),
            ["*config*", "api key"]
        );
        assert_eq!(
            command_patterns("cd src && grep -rn decode . | sort"),
            ["decode"]
        );
        assert_eq!(
            command_patterns("foreach ($f in $x) { rg -i 'fn main' $f }"),
            ["fn main"]
        );
        assert!(command_patterns("cargo test").is_empty());
    }

    #[test]
    fn topic_words_skip_stopwords_and_short_words() {
        let words = topic_words("dime dónde está la configuración de opencode en windows");
        assert!(words.contains(&"opencode".to_owned()), "{words:?}");
        assert!(words.contains(&"windows".to_owned()), "{words:?}");
        assert!(!words.iter().any(|w| w == "de" || w == "la"), "{words:?}");
    }

    #[test]
    fn hits_parse_windows_and_context_lines() {
        let cwd = Path::new("C:/repo");
        let hit = parse_hit("C:\\repo\\src\\a.rs:12:fn x() {", cwd).unwrap();
        assert_eq!(
            (hit.line, hit.text.as_str(), hit.context),
            (12, "fn x() {", false)
        );
        assert!(parse_hit("src/a.rs:13-  y", cwd).unwrap().context);
        assert!(parse_hit("error: 12: bad", cwd).is_none());
    }

    #[test]
    fn old_full_outputs_are_removed() {
        let p = Project::new(&[]);
        let dir = p.store();
        std::fs::create_dir_all(&dir).unwrap();
        let old = dir.join("1.txt");
        std::fs::write(&old, "x").unwrap();
        let past = SystemTime::now() - KEEP_FULL - Duration::from_secs(60);
        std::fs::File::options()
            .write(true)
            .open(&old)
            .unwrap()
            .set_modified(past)
            .unwrap();
        let kept = store_full(&dir, "new").unwrap();
        assert!(!old.exists() && kept.exists());
    }
}
