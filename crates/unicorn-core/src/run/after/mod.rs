//! La salida de un comando que la IA ya corrió por su cuenta (un script, un bucle, un pipe que
//! el hook no reescribe). La usa `unicorn hook post-tool`: el comando corrió crudo y Unicorn
//! solo decide cómo vuelve la salida a la IA.
//!
//! Interviene si entiende la salida: la mayoría de sus líneas son `archivo:línea:texto`
//! (`grep`, `rg`, `Select-String`) o una ruta por línea (`find`, `Get-ChildItem -Name`,
//! `% FullName`), y las rutas existen. Las demás líneas (encabezados del script, otra salida)
//! van tal cual, arriba. Lo de `[search] exclude` sale siempre, salvo que el comando lo nombre. Según
//! el tamaño (`output.min_tokens`):
//!
//! - **Hasta `min_tokens`:** solo reordena. Las mismas líneas, lo más relacionado primero y lo ya
//!   visto o de carpetas de dependencias al final; sin extractos ni recortes, que la harían
//!   perder resultados o pesar más.
//! - **Más grande:** la achica con los techos proporcionales de [`crate::budget`]: oculta las
//!   carpetas de dependencias o de compilación, ordena por el tema (el patrón del comando y, en
//!   rutas, el último pedido del usuario si separa con claridad) o agrupa por carpeta. Lo omitido
//!   se cuenta y la salida completa queda guardada para leerla con `unicorn cat`.
//!
//! Ante la duda (texto sin estructura, tablas, rutas que no existen, nada que cambiar) devuelve
//! `None` y la IA recibe la salida original.

mod filter;
mod paths;
mod shape;
#[cfg(test)]
mod tests;
mod topic;

use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{Duration, SystemTime};

use regex::Regex;

use super::analyze::{self, Intent};
use super::found::{Found, Hit, Output};
use super::page;
use super::strikes;
use crate::budget::Proportional;
use crate::config::Config;
use crate::exclude::Exclusions;
use crate::memory::recent::{Kind, Recent, ago};
use crate::tokens::{chars_for, tokens_for};
use filter::{drop_shown, hide_noise, noise_dir};
use paths::{by_topic, paths_page};
use shape::{Form, Shaped, named_dirs, shape, words};
use topic::{command_patterns, topic_words};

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

/// Al achicar, las líneas sin forma pueden ocupar hasta esta fracción del tope; si ocupan más,
/// achicar sería recortar sobre todo lo que se ordena y se deja la salida original.
const REST_MAX_SHARE: f32 = 0.5;
/// Salidas completas guardadas: se borran a las 24 h.
const KEEP_FULL: Duration = Duration::from_secs(24 * 60 * 60);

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
    let mut lines: Vec<&str> = ran.stdout.lines().collect();
    let mut shaped = shape(&lines, ran.cwd, &named_dirs(ran.command, ran.cwd))?;
    let exclusions = Exclusions::new(&config.search.exclude, ran.cwd).naming(words(ran.command));
    let hidden = shaped.hide(&exclusions);
    if shaped.rows.is_empty() {
        // el comando apuntaba a lo excluido sin nombrarlo: no hay otra cosa que mostrar
        return None;
    }
    lines.retain(|l| !hidden.contains(l.trim_end_matches(['\r', '\0'])));
    let job = Job {
        ran,
        config,
        patterns: command_patterns(ran.command),
        topic,
        tokens_before: tokens_for(ran.stdout.chars().count()),
    };
    let budget = match &shaped.out.found {
        Found::Lines(_) => {
            Proportional::search_budgets(&config.output, job.tokens_before).map(|b| b.total_tokens)
        }
        _ => Proportional::list_ceiling(&config.output, job.tokens_before),
    };
    let page = match budget {
        None => reorder(&job, &shaped, &recent, !hidden.is_empty())?,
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
/// si el orden no cambia y no se sacó nada (`excluded`).
fn reorder(job: &Job, shaped: &Shaped, recent: &Recent, excluded: bool) -> Option<Page> {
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
    if rows == shaped.rows && !excluded {
        return None;
    }
    let mut text = format!(
        "-- {} reordered by unicorn: most related first{}\n",
        shaped.form.count(rows.len()),
        if excluded { "" } else { ", nothing omitted" }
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
            let intent = Intent::new(&job.patterns, &[], &[]).configured(job.config);
            analyze::rank_lines(hits, &intent, job.ran.cwd)
                .units
                .into_iter()
                .map(|u| u.path)
                .collect()
        }
        Found::Files(paths) => {
            by_topic(paths, &job.patterns, job.topic, job.config).unwrap_or_default()
        }
        _ => vec![],
    }
}

/// La salida achicada a `budget` tokens con los topes de una respuesta de Unicorn. Las líneas
/// sin forma van tal cual; ellas, la cabecera y el aviso de lo ya visto ocupan parte del tope.
/// `None` si no cabe o no ahorra.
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
    let (form, rows) = (shaped.form, shaped.rows.len());
    let out = &mut shaped.out;
    let hidden = hide_noise(out);
    // lo que este agente ya vio hace poco sale: si repite, es porque no le alcanzó
    let (left, age) = drop_shown(out, recent);
    let note = age
        .map(|age| shown_note(form, left, age))
        .unwrap_or_default();
    // la cabecera se mide con el nombre más largo que puede tener la salida guardada
    let longest = ran.full.map_or_else(
        || store.join(format!("{}.txt", u128::MAX)),
        Path::to_path_buf,
    );
    let reserved = tokens_for(
        rest.chars().count()
            + note.chars().count()
            + header(job, form, rows, &longest).chars().count(),
    );
    let avail = budget.checked_sub(reserved).filter(|&b| b > 0)?;
    let page = (age.is_none() || left > 0)
        .then(|| {
            page_of(
                out,
                &job.patterns,
                job.topic,
                ran.cwd,
                config,
                avail,
                hidden > 0,
            )
        })
        .flatten();
    let page = match (page, age) {
        (Some(page), _) => Page {
            text: rest + &note + &page.text,
            ..page
        },
        // todo ya visto: la salida tal cual, que ya trae sus otras líneas
        (None, Some(age)) => as_is(lines, form, budget, age)?,
        (None, None) => return None,
    };
    let (full, stored) = full_output(ran, store)?;
    let text = header(job, form, rows, &full) + &page.text;
    // no alcanza con no pesar más: reemplazar la salida solo vale si ahorra
    if tokens_for(text.chars().count()) >= job.tokens_before {
        if stored {
            let _ = std::fs::remove_file(&full);
        }
        return None;
    }
    Some(Page { text, ..page })
}

/// El aviso de que se sacó lo ya visto, con lo que queda.
fn shown_note(form: Form, left: usize, age: u64) -> String {
    format!(
        "-- already shown {}; showing the {} not shown then\n",
        ago(age),
        form.count(left)
    )
}

/// Dónde queda la salida completa: el archivo del agente o uno propio (`true`: es propio y hay
/// que borrarlo si al final no se interviene).
fn full_output(ran: &Ran, store: &Path) -> Option<(PathBuf, bool)> {
    match ran.full {
        Some(path) => Some((path.to_path_buf(), false)),
        None => Some((store_full(store, ran.stdout)?, true)),
    }
}

/// La primera línea de una salida achicada: cuántas filas con forma tenía, cuánto pesaba y cómo
/// leerla entera.
fn header(job: &Job, form: Form, rows: usize, full: &Path) -> String {
    format!(
        "-- {} reduced by unicorn (~{} tokens); full output: unicorn cat {}\n",
        form.count(rows),
        job.tokens_before,
        quote(&format!(
            "{}:1-200",
            full.to_string_lossy().replace('\\', "/")
        ))
    )
}

/// Las líneas sin forma, tal cual y en su orden, con un aviso; vacío si no hay.
fn rest_block(rest: &[&str]) -> String {
    if rest.is_empty() {
        return String::new();
    }
    let mut text = format!(
        "-- {} of other output, as is:\n",
        super::plural(rest.len(), "line", "lines")
    );
    push_lines(&mut text, rest);
    // neutro: al agrupar o al ocultar dependencias, lo que sigue no va por relevancia
    text.push_str("-- the rest:\n");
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
    budget_tokens: usize,
    hid_noise: bool,
) -> Option<Page> {
    Some(match &out.found {
        Found::Lines(hits) => hits_page(out, hits, patterns, cwd, config, budget_tokens),
        Found::Files(paths) => paths_page(
            out,
            paths,
            patterns,
            topic,
            config,
            budget_tokens,
            hid_noise,
        ),
        _ => return None,
    })
}

/// La IA ya vio todo lo que se podía mostrar y volvió a pedirlo: la salida tal cual, desde el
/// principio, hasta el techo.
fn as_is(lines: &[&str], form: Form, budget: usize, age: u64) -> Option<Page> {
    let mut text = format!(
        "-- all already shown {}: the output as is, up to the limit\n",
        ago(age)
    );
    let mut room = chars_for(budget).saturating_sub(text.chars().count());
    let mut shown = 0;
    for line in lines {
        let len = line.chars().count() + 1;
        if len > room {
            break;
        }
        room -= len;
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
    Some(Page {
        text,
        level: Level::Noise,
        // ya estaba anotado: la ventana corre desde que lo vio por primera vez
        shown: vec![],
    })
}

/// El comando ya pasó por Unicorn (lo reescribió el hook o la IA lo escribió así): su salida ya
/// está achicada.
fn runs_unicorn(command: &str) -> bool {
    static RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"(?i)(?:^|[;&|(\s/\\"'])unicorn(?:\.exe)?["']?\s"#).unwrap());
    RE.is_match(command)
}

/// Coincidencias ordenadas como en `unicorn rg`, con el patrón del comando como tema y el
/// presupuesto disponible repartido con la proporción de `[output]`.
fn hits_page(
    out: &Output,
    hits: &[Hit],
    patterns: &[String],
    cwd: &Path,
    config: &Config,
    budget_tokens: usize,
) -> Page {
    let intent = Intent::new(patterns, &[], &[]).configured(config);
    let ranked = analyze::rank_lines(hits, &intent, cwd);
    let o = &config.output;
    let request = page::Request {
        out,
        intent: &intent,
        limits: o,
        max_lines: config.run.max_lines,
        tally: &strikes::Tally::NEUTRAL,
        policy: page::Policy::Reduce(budget_tokens),
    };
    let page = page::lines(&request, hits, &ranked, &[], |_| page::Annex::default());
    Page {
        text: page.text,
        level: Level::Ranked,
        shown: page.shown,
    }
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
