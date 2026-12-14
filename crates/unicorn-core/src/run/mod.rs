//! `unicorn <comando conocido> … [--words "…"] [--weight "…"]`: reconoce el comando, ejecuta
//! la herramienta real (o el respaldo interno), lee su salida, la ordena por relevancia y la
//! devuelve en 2 niveles.
//!
//! Piezas separadas: [`tool`] (lista blanca y palabras reservadas), [`exec`] y [`real`]
//! (ejecución sin shell), [`builtin`] (respaldo), [`found`] (salida normalizada), [`analyze`]
//! (ranking), [`page`] (render) y [`strikes`].
pub mod after;
pub(crate) mod analyze;
mod archives;
mod args;
mod builtin;
mod exclude;
mod exec;
mod found;
mod glob;
mod group_paths;
mod page;
mod real;
mod related;
mod split;
mod strikes;
#[cfg(test)]
mod tests_tools;
mod tool;
pub mod web;
mod words;
mod wrap;

use std::path::Path;

use anyhow::Result;

use self::args::Arg;
use self::found::{Content, Found, Output};
use self::strikes::Status;
use self::tool::{Family, Tool};
use crate::config::Config;
use crate::content;
use crate::exclude::Exclusions;
use crate::memory::recent::{Kind, Recent};
use crate::model::{Mode, Query};
use crate::tokenize::{fold, fold_tokens};

pub(crate) use builtin::split_target;
pub use wrap::{Shell, invocation, rewrite};

/// Cómo se usa Unicorn: lo mismo en la skill y en el hook de inicio de sesión. La skill del
/// repositorio (`skills/unicorn/SKILL.md`): la que instala el instalador.
const SKILL: &str = include_str!("../../../../skills/unicorn/SKILL.md");

/// Texto para la IA (lo inyecta `unicorn hook session-start`): la skill sin su frontmatter.
pub fn guide() -> &'static str {
    SKILL
        .strip_prefix("---")
        .and_then(|rest| rest.split_once("\n---"))
        .map_or(SKILL, |(_, body)| body.trim_start_matches('-').trim_start())
}

/// Comandos que se aceptan, como los nombra la guía.
pub const COMMANDS: &[&str] = &[
    "rg",
    "grep",
    "find",
    "ls",
    "cat",
    "head",
    "tail",
    "sed",
    "Select-String",
    "Get-ChildItem",
    "Get-Content",
    "web",
    "curl",
    "Invoke-WebRequest",
    "fd",
    "tree",
    "git grep",
    "findstr",
];

/// Ejecuta la línea de comando ya separada en argumentos (sin `unicorn`) en `cwd`.
pub fn execute_in(argv: &[String], cwd: &Path) -> Result<String> {
    execute_in_measured(argv, cwd).map(|(text, _)| text)
}

/// Como [`execute_in`] en la carpeta actual, con lo medido para las estadísticas (no escribe nada: eso lo hace quien
/// llama, después de responder, con [`crate::stats::record`]).
pub fn execute_measured(argv: &[String]) -> Result<(String, crate::stats::Sample)> {
    let cwd = std::env::current_dir()?;
    execute_in_measured(argv, &cwd)
}

/// Como [`execute_in`], con lo medido para las estadísticas.
pub fn execute_in_measured(argv: &[String], cwd: &Path) -> Result<(String, crate::stats::Sample)> {
    let argv = tool::join_subcommand(argv);
    let argv = &archives::translate(&argv).unwrap_or(argv);
    let (text, mut sample) = crate::stats::measure(
        cwd,
        query_fingerprint(argv, cwd),
        |text: &String| text.chars().count(),
        || run_in(argv, cwd),
    )?;
    sample.opened = read_targets(argv, cwd);
    Ok((text, sample))
}

/// Archivos que lee una lectura (`cat`, `head`, `sed -n`…), con la misma interpretación de
/// archivos, opciones y valores que la ejecución: la memoria de archivos los anota como
/// abiertos.
fn read_targets(argv: &[String], cwd: &Path) -> Vec<String> {
    let Some(tool) = argv.first().and_then(|first| Tool::recognize(first)) else {
        return vec![];
    };
    if tool.family() != Family::Read {
        return vec![];
    }
    let (rest, _, _) = tool::reserved(&argv[1..]);
    builtin::read_slices(tool, &tool.scan(&rest), &mut vec![])
        .into_iter()
        .map(|slice| builtin::split_target(&slice.path).0.to_owned())
        .filter(|path| content::is_file(&cwd.join(path)))
        .collect()
}

/// Huella de lo que busca la consulta: `--words`, `--weight` y los argumentos libres que no son
/// una ruta que existe (el patrón, la pregunta web). Los valores de las opciones no cuentan.
fn query_fingerprint(argv: &[String], cwd: &Path) -> Vec<u32> {
    let Some(tool) = argv.first().and_then(|first| Tool::recognize(first)) else {
        return vec![];
    };
    let (rest, words, weight) = tool::reserved(&argv[1..]);
    let parsed = tool.scan(&rest);
    let free = args::positionals(&parsed)
        .into_iter()
        .filter(|a| !content::exists(&cwd.join(a)));
    crate::stats::fingerprint(words.iter().chain(&weight).map(String::as_str).chain(free))
}

fn run_in(argv: &[String], cwd: &Path) -> Result<String> {
    let Some(first) = argv.first() else {
        return Ok(unsupported(""));
    };
    let Some(tool) = Tool::recognize(first) else {
        return Ok(unsupported(first));
    };
    let (rest, words, weight) = tool::reserved(&argv[1..]);
    let config = Config::load(cwd)?;
    match tool.family() {
        Family::Web | Family::Fetch => web::execute(tool, &rest, &words, cwd, &config),
        _ => local(tool, &rest, &words, &weight, cwd, &config),
    }
}

fn unsupported(cmd: &str) -> String {
    format!(
        "-- error: `{cmd}` is not supported; use one of: {}\n",
        COMMANDS.join(", ")
    )
}

/// Patrones que escribió la IA (para saber qué busca). Los de las búsquedas de contenido salen de
/// [`builtin::written`], la misma lectura que usa la ejecución.
fn patterns(tool: Tool, parsed: &[Arg]) -> Vec<String> {
    let own = |v: Vec<&str>| v.into_iter().map(str::to_owned).collect::<Vec<_>>();
    match tool {
        Tool::Rg | Tool::Grep | Tool::GitGrep | Tool::SelectString | Tool::Findstr => {
            match builtin::written(tool, parsed) {
                builtin::Written::Flags(p) | builtin::Written::Positional(p) => p,
                builtin::Written::File | builtin::Written::Absent => vec![],
            }
        }
        Tool::Find => own(args::values(
            parsed,
            &["-name", "-iname", "-path", "-ipath"],
        )),
        Tool::GetChildItem => own(args::values_ci(parsed, &["-filter", "-include"])),
        Tool::Fd => own(args::positionals(parsed).into_iter().take(1).collect()),
        Tool::Tree => own(args::values(parsed, &["-P"])),
        _ => vec![],
    }
}

/// Palabras que entran al patrón armado: las de 3 letras o más y las que llevan números (`k1`).
fn pattern_term(w: &str) -> bool {
    w.chars().count() >= 3 || w.chars().any(|c| c.is_ascii_digit())
}

/// `unicorn rg --words "page bytes"`: la búsqueda no trae patrón, así que se arma uno con las
/// palabras y sus sinónimos (`-i -e page -e bytes -e size…`). `None` si ya hay patrón o no
/// es una búsqueda.
fn words_search(tool: Tool, argv: &[String], words: &[String], cwd: &Path) -> Option<Vec<String>> {
    if !matches!(tool, Tool::Rg | Tool::Grep | Tool::SelectString) || words.is_empty() {
        return None;
    }
    let parsed = tool.scan(argv);
    let has_pattern = match builtin::written(tool, &parsed) {
        // sin `-e`, el primer posicional es el patrón, salvo que sea una ruta que existe
        // (`unicorn rg --words "…" src/`)
        builtin::Written::Positional(_) => args::positionals(&parsed)
            .first()
            .is_some_and(|p| !content::exists(&cwd.join(p))),
        builtin::Written::Flags(_) | builtin::Written::File => true,
        // `rg --files` lista archivos: no lleva `-e`; `--words` ordena igual por `Intent`
        builtin::Written::Absent => tool == Tool::Rg && args::has(&parsed, &["--files"]),
    };
    if has_pattern {
        return None;
    }
    // las palabras enteras, como las escribió la IA: `llama_decode` no se parte en `llama` y
    // `decode` (en un repo grande traerían cientos de miles de líneas). Lo que no es letra,
    // dígito ni `_` pasa a `.` (`n-gpu-layers`, `tokenizer.ggml.model`), así el patrón sirve
    // igual en rg, grep y Select-String sin escapes.
    let mut base: Vec<String> = vec![];
    for w in words.iter().flat_map(|w| w.split([' ', ','])) {
        // En chino, japonés o tailandés no hay espacios: una pregunta entera llega como una sola
        // "palabra" y nunca coincide. Ahí van sus palabras, como las parte el tokenizador.
        if crate::tokenize::has_unspaced(w) {
            for part in fold_tokens(w) {
                if part.chars().count() >= 2 && !base.contains(&part) {
                    base.push(part);
                }
            }
            continue;
        }
        let w: String = fold(w)
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '_' {
                    c
                } else {
                    '.'
                }
            })
            .collect();
        let w = w.trim_matches('.').to_owned();
        if pattern_term(&w) && !crate::tokenize::is_stopword(&w) && !base.contains(&w) {
            base.push(w);
        }
    }
    if base.is_empty() {
        return None;
    }
    let mut terms = base.clone();
    for t in crate::expand::Synonyms::new(&base, true).terms() {
        let t = fold(&t.text);
        if pattern_term(&t) && t.chars().all(char::is_alphanumeric) && !terms.contains(&t) {
            terms.push(t);
        }
    }
    let mut out: Vec<String> = vec![];
    match tool {
        Tool::SelectString => {
            out.extend(["-Pattern".to_owned(), terms.join(",")]);
            out.extend(argv.iter().cloned());
            let has_path = !args::values_ci(&parsed, &["-path", "-literalpath"]).is_empty()
                || !args::positionals(&parsed).is_empty();
            if !has_path {
                out.extend(["-Path".to_owned(), ".".to_owned()]);
            }
        }
        _ => {
            if tool == Tool::Grep {
                out.push("-r".to_owned());
            }
            out.push("-i".to_owned());
            for t in &terms {
                out.extend(["-e".to_owned(), t.clone()]);
            }
            out.extend(argv.iter().cloned());
            if tool == Tool::Grep && args::positionals(&parsed).is_empty() {
                out.push(".".to_owned());
            }
        }
    }
    Some(out)
}

fn local(
    tool: Tool,
    argv: &[String],
    words: &[String],
    weight: &[String],
    cwd: &Path,
    config: &Config,
) -> Result<String> {
    // `--words` sin patrón: el patrón se arma con las palabras y sus sinónimos
    let built;
    let typed = tool.scan(argv);
    let generated = words_search(tool, argv, words, cwd);
    let explicit = generated.is_none();
    let argv = match generated {
        Some(v) => {
            built = v;
            &built[..]
        }
        None => argv,
    };
    let parsed = tool.scan(argv);
    if let Some(reason) = tool::refusal(tool, &parsed) {
        return Ok(format!("-- error ({}): {reason}\n", tool.name()));
    }
    // no es una lectura: la herramienta real tal cual, sin ranking ni strike
    if tool::is_direct(tool, &parsed) {
        return Ok(match real::direct(tool.name(), argv, cwd, &config.run) {
            Ok(ran) => page::direct(tool.name(), &ran, &config.output),
            Err(e) => format!("-- error ({}): {e:#}\n", tool.name()),
        });
    }
    // la intención sale de lo que escribió la IA, no de los sinónimos que sumó Unicorn
    let mut intent =
        analyze::Intent::new(&patterns(tool, &typed), words, weight).configured(config);
    // solo el patrón que escribió la IA identifica una definición; el armado con `--words` no
    if explicit
        && intent.has_ranking_words()
        && tool.family() == Family::Search
        && let Some((name, insensitive)) = builtin::single_pattern(tool, &typed)
    {
        intent.set_exact(&name, insensitive);
    }
    let exclusions =
        Exclusions::new(&config.search.exclude, cwd).naming(exclude::named(tool, &parsed));
    let shortcut = if tool.family() == Family::Read {
        shortcut(tool, &parsed, cwd)?
    } else {
        None
    };
    let mut out = match shortcut {
        Some(out) => out,
        None => match real::run(tool, argv, cwd, &config.run, &exclusions) {
            Ok(out) => out,
            Err(e) => {
                let out = Output::new(Found::Files(vec![]), tool.name());
                strikes::record(cwd, Status::Error, &config.strikes);
                return Ok(page::error(&out, &format!("{e:#}")));
            }
        },
    };
    if let Some(message) = out.error.clone().filter(|_| out.found.is_empty()) {
        strikes::record(cwd, Status::Error, &config.strikes);
        return Ok(page::error(&out, &message));
    }
    exclude::apply(&mut out, &exclusions);
    // releer un archivo es legítimo: solo las búsquedas usan la memoria corta (y pagan la
    // identidad del agente)
    let recent = (!matches!(out.found, Found::Content(_)))
        .then(|| Recent::load(cwd, config.memory.recent_secs));
    let paging = Paging {
        out: &out,
        intent: &intent,
        cwd,
        config,
        exclusions: &exclusions,
        recent: recent.as_ref(),
    };
    note_found(&out.found);
    // solo las coincidencias llevan anexo, así que solo ellas sugieren
    let (text, shown, suggested) = match &out.found {
        Found::Lines(hits) => {
            let page = paging.lines(hits);
            (page.text, page.shown, page.suggested)
        }
        Found::Files(files) => {
            let (text, shown) = paging.files(files);
            (text, shown, vec![])
        }
        Found::Counts(counts) => {
            let (text, shown) = paging.counts(counts);
            (text, shown, vec![])
        }
        Found::Content(c) if intent.words.is_empty() => {
            (page::content_plain(&out, c, &config.output), vec![], vec![])
        }
        Found::Content(c) => (paging.content(c), vec![], vec![]),
    };
    if let Some(mut recent) = recent {
        recent.remember(Kind::Shown, &shown);
        recent.remember(Kind::Suggested, &suggested);
        recent.save();
    }
    Ok(text)
}

/// Anota para las estadísticas el tipo de la consulta y lo que habría dado la herramienta sola.
fn note_found(found: &Found) {
    let kind = match found {
        Found::Lines(_) => crate::stats::Kind::Search,
        Found::Files(_) | Found::Counts(_) => crate::stats::Kind::List,
        Found::Content(c) if c.path.as_deref().is_some_and(crate::content::is_opaque) => {
            crate::stats::Kind::Document
        }
        Found::Content(_) => crate::stats::Kind::Read,
    };
    crate::stats::note_raw(kind, found.raw_chars());
}

/// Lo que ya se le dio a este agente va al final, en su orden. Devuelve la línea que lo dice
/// (o que avisa que no hay nada nuevo); `None` si no había nada ya dado.
fn demote<T>(
    items: &mut Vec<T>,
    path: impl Fn(&T) -> &str,
    recent: Option<&Recent>,
) -> Option<String> {
    let recent = recent?;
    let ages: Vec<Option<u64>> = items
        .iter()
        .map(|item| recent.age(Kind::Shown, path(item)))
        .collect();
    let youngest = ages.iter().flatten().min().copied()?;
    let (fresh, seen): (Vec<_>, Vec<_>) = std::mem::take(items)
        .into_iter()
        .zip(ages)
        .partition(|(_, age)| age.is_none());
    let nothing_new = fresh.is_empty();
    items.extend(fresh.into_iter().map(|(item, _)| item));
    let start = items.len();
    items.extend(seen.into_iter().map(|(item, _)| item));
    let mut names: Vec<&str> = vec![];
    for item in &items[start..] {
        let p = path(item);
        if !names.contains(&p) {
            names.push(p);
        }
    }
    Some(page::already_shown(&names, youngest, nothing_new))
}

/// Un candidato de la memoria tiene que ver con la búsqueda: comparte `--words` o `--weight`,
/// o, sin ellas, alguna palabra del patrón (de 3 letras o más) en su ruta o su texto.
fn memory_relates(intent: &analyze::Intent, path: &str, text: &str) -> bool {
    if intent.has_ranking_words() {
        return intent.relates(path, text);
    }
    let hay = fold(&format!("{path}\n{text}"));
    intent
        .pattern
        .iter()
        .map(|w| fold(w))
        .any(|w| w.chars().count() >= 3 && hay.contains(&w))
}

/// Resultados que se miran para decidir si la búsqueda respondió.
const TOP_RESULTS: usize = 3;
/// Cobertura mínima del mejor de esos resultados para no marcar la búsqueda como floja.
const WEAK_COVERAGE: f32 = 0.5;

/// La mejor cobertura entre los primeros `TOP_RESULTS`.
fn best_coverage(coverages: impl Iterator<Item = f32>) -> f32 {
    coverages.take(TOP_RESULTS).fold(0.0f32, f32::max)
}

/// Lo que comparte la página de cada tipo de salida de una búsqueda local.
struct Paging<'a> {
    out: &'a Output,
    intent: &'a analyze::Intent,
    cwd: &'a Path,
    config: &'a Config,
    exclusions: &'a Exclusions,
    /// Lo que ya se le dio a este agente.
    recent: Option<&'a Recent>,
}

impl Paging<'_> {
    fn record(&self, status: Status) -> strikes::Tally {
        strikes::record(self.cwd, status, &self.config.strikes)
    }

    /// La página de coincidencias, con lo que quedó a la vista y lo que sugirió.
    fn lines(&self, hits: &[found::Hit]) -> page::LinesPage {
        let intent = self.intent;
        let mut ranked = analyze::rank_lines(hits, intent, self.cwd);
        let already = demote(&mut ranked.units, |u| u.path.as_str(), self.recent);
        let best = best_coverage(ranked.units.iter().map(|u| u.coverage));
        let status = if self.out.found.is_empty() {
            Status::Empty
        } else if intent.has_ranking_words()
            && (ranked.nothing_related || (!intent.words.is_empty() && best < WEAK_COVERAGE))
        {
            Status::Weak
        } else {
            Status::Ok
        };
        let tally = self.record(status);
        let names = if status == Status::Weak {
            crate::suggest::suggestions(&intent.words, &intent.pattern, &ranked.ranked)
        } else {
            vec![]
        };
        let limits = &self.config.output;
        let searched = status == Status::Ok;
        let annex = |top: &[analyze::Unit]| {
            if !searched {
                return page::Annex::default();
            }
            let mut lines = related::annex(
                top,
                hits,
                intent,
                &related::Place {
                    cwd: self.cwd,
                    exclusions: self.exclusions,
                },
                limits.related_tokens,
                limits.related_max,
                |q, texts| crate::neural::similarities(crate::neural::Model::Code, q, texts),
            );
            let (line, suggested) = self
                .memory_line(top, hits, &lines.join("\n"))
                .map_or((None, vec![]), |(l, s)| (Some(l), s));
            lines.extend(line);
            page::Annex { lines, suggested }
        };
        let request = self.request(intent, &tally);
        let mut page = page::lines(&request, hits, &ranked, &names, annex);
        // la memoria aprende de la etapa alta y de lo sugerido que se vio
        if searched && !page.top.is_empty() {
            crate::stats::note_memory(page.top.clone(), page.suggested.clone());
        }
        page.text = already.unwrap_or_default() + &page.text;
        page
    }

    /// La línea `-- often used with:` de la memoria de archivos y las rutas que sugiere, si hay
    /// algo verificado y no se le sugirió ya a este agente. No anota nada: lo hace
    /// [`Paging::lines`] con lo que entró en la página.
    fn memory_line(
        &self,
        top: &[analyze::Unit],
        hits: &[found::Hit],
        also: &str,
    ) -> Option<(String, Vec<String>)> {
        let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
        let mut shown: Vec<String> = Vec::new();
        for path in top
            .iter()
            .map(|u| &u.path)
            .chain(hits.iter().map(|h| &h.path))
        {
            if seen.insert(path) {
                shown.push(path.clone());
            }
        }
        let fingerprint = crate::stats::current_fingerprint();
        let relates = |path: &str, text: &str| memory_relates(self.intent, path, text);
        let suggested_before = self
            .recent
            .map(|r| r.paths(Kind::Suggested))
            .unwrap_or_default();
        crate::memory::suggestion(&crate::memory::SuggestRequest {
            cwd: self.cwd,
            shown: &shown,
            fingerprint: &fingerprint,
            also,
            relates: &relates,
            exclusions: self.exclusions,
            max_shown: self.config.output.often_used_max,
            suggested_before: &suggested_before,
        })
    }

    /// La página de rutas y las que quedaron a la vista.
    fn files(&self, files: &[String]) -> (String, Vec<String>) {
        let (mut items, omitted, status) = rank_files(self.out, files, self.intent);
        let already = demote(&mut items, String::as_str, self.recent);
        let head = format!(
            "-- {} ({}):",
            plural(files.len(), "file", "files"),
            self.out.engine
        );
        let (text, shown) = self.paths(status, &head, &items, omitted);
        let listed = shown.into_iter().map(|i| items[i].clone()).collect();
        (already.unwrap_or_default() + &text, listed)
    }

    fn counts(&self, counts: &[(String, u64)]) -> (String, Vec<String>) {
        let paths: Vec<String> = counts.iter().map(|(p, _)| p.clone()).collect();
        let (mut order, omitted, status) = rank_files(self.out, &paths, self.intent);
        let already = demote(&mut order, String::as_str, self.recent);
        let by_path: std::collections::HashMap<&str, u64> =
            counts.iter().map(|(p, n)| (p.as_str(), *n)).collect();
        let items: Vec<String> = order
            .iter()
            .map(|p| format!("{p}:{}", by_path.get(p.as_str()).copied().unwrap_or(0)))
            .collect();
        // el total sumado, aunque la lista se corte
        let total: u64 = counts.iter().map(|(_, n)| n).sum();
        let head = format!(
            "-- {total} {} in {} ({}):",
            if total == 1 { "match" } else { "matches" },
            plural(counts.len(), "file", "files"),
            self.out.engine
        );
        let (text, shown) = self.paths(status, &head, &items, omitted);
        let listed = shown.into_iter().map(|i| order[i].clone()).collect();
        (already.unwrap_or_default() + &text, listed)
    }

    /// Página de rutas (archivos o conteos) ya ordenadas, y los índices de las que se ven.
    fn paths(
        &self,
        status: Status,
        head: &str,
        items: &[String],
        omitted: usize,
    ) -> (String, Vec<usize>) {
        let tally = self.record(status);
        let omitted = page::omitted_line(omitted, ("file", "files"), self.intent);
        page::paths(&self.request(self.intent, &tally), head, items, omitted)
    }

    /// Lo que comparten las páginas de una respuesta de Unicorn.
    fn request<'a>(
        &'a self,
        intent: &'a analyze::Intent,
        tally: &'a strikes::Tally,
    ) -> page::Request<'a> {
        page::Request {
            out: self.out,
            intent,
            limits: &self.config.output,
            max_lines: self.config.run.max_lines,
            tally,
            policy: page::Policy::Answer,
        }
    }

    fn content(&self, c: &Content) -> String {
        let (out, intent, limits) = (self.out, self.intent, &self.config.output);
        let parts = analyze::rank_content(c, intent, self.cwd);
        let unrelated = parts.iter().filter(|(_, r)| !r).count();
        let nothing_related = !parts.is_empty() && unrelated == parts.len();
        // misma regla que con archivos: desde 2 sin relación se omiten (si queda alguna)
        let omit = !nothing_related && unrelated >= intent.search.omit_unrelated_from;
        let kept: Vec<_> = parts
            .into_iter()
            .filter(|(_, r)| !omit || *r)
            .map(|(p, _)| p)
            .collect();
        let best = best_coverage(
            kept.iter()
                .map(|r| intent.coverage(r.candidate.origin.path(), &r.candidate.content)),
        );
        let status = if kept.is_empty() || nothing_related || best < WEAK_COVERAGE {
            Status::Weak
        } else {
            Status::Ok
        };
        let tally = self.record(status);
        if kept.is_empty() || nothing_related {
            // nada responde: el contenido tal cual, con la señal de que no respondió
            let path = c.path.as_deref().unwrap_or("-");
            let mut s = format!("-- no part of {path} answers --words; content as is:\n");
            s.push_str(&page::content_plain(out, c, limits));
            let mut foot = vec![];
            page::strikes_foot(&mut foot, &tally, &[]);
            for f in foot {
                s.push_str(&f);
                s.push('\n');
            }
            s
        } else {
            let omitted = if omit { unrelated } else { 0 };
            page::content_words(out, c, &kept, omitted, intent, limits, &tally)
        }
    }
}

/// `1 file` / `3 files`.
fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// Rutas ordenadas por relevancia, sin las que no tienen relación (desde 2, si queda alguna), la
/// cantidad omitida y cómo salió la búsqueda.
fn rank_files(
    out: &Output,
    paths: &[String],
    intent: &analyze::Intent,
) -> (Vec<String>, usize, Status) {
    let order = analyze::rank_paths(paths, intent);
    let ordered: Vec<&String> = order.iter().map(|&i| &paths[i]).collect();
    let (omit, nothing_related) = analyze::unrelated_files(
        ordered.iter().map(|p| (p.as_str(), intent.relates(p, ""))),
        intent.search.omit_unrelated_from,
    );
    let omitted = omit.len();
    let items: Vec<String> = ordered
        .iter()
        .filter(|p| !omit.contains(p.as_str()))
        .map(|p| (*p).clone())
        .collect();
    let status = if out.found.is_empty() {
        Status::Empty
    } else if intent.has_ranking_words() && nothing_related {
        Status::Weak
    } else {
        Status::Ok
    };
    (items, omitted, status)
}

/// Atajos propios de lectura: `ARCHIVO:A-B`, `ARCHIVO:A` y `ARCHIVO#nombre`, si no existe un
/// archivo con ese nombre literal.
fn shortcut(tool: Tool, parsed: &[Arg], cwd: &Path) -> Result<Option<Output>> {
    let files = args::positionals(parsed);
    let files: Vec<&str> = match tool {
        // el script de sed no es un archivo
        Tool::Sed if args::values(parsed, &["-e", "--expression"]).is_empty() => {
            files.into_iter().skip(1).collect()
        }
        _ => files,
    };
    let [file] = files.as_slice() else {
        return Ok(None);
    };
    if content::exists(&cwd.join(file)) {
        return Ok(None);
    }
    let (path, target) = builtin::split_target(file);
    if !content::is_file(&cwd.join(path)) {
        return Ok(None);
    }
    let (from, to) = match target {
        Some(builtin::Target::Symbol(name)) => return definition(path, name, cwd).map(Some),
        Some(builtin::Target::Lines { from, to }) => (from, to),
        None => return Ok(None),
    };
    let file = content::read_text(&cwd.join(path))?;
    let slice = builtin::Slice {
        path: path.replace('\\', "/"),
        from: from.max(1),
        to: Some(to),
        last: None,
        matching: None,
        numbered: false,
    };
    let content = builtin::apply_slice(&file.text, &slice)?;
    let mut out = Output::new(Found::Content(content), "unicorn");
    out.notes
        .extend(builtin::converted_note(&slice.path, &file));
    Ok(Some(out))
}

/// `ARCHIVO#nombre`: la definición entera de `nombre` en ese archivo.
fn definition(path: &str, name: &str, cwd: &Path) -> Result<Output> {
    let mut q = Query::new(name);
    q.mode = Some(Mode::Symbol);
    q.paths = vec![cwd.join(path)];
    q.limits.min_score = None;
    let found = crate::retrieve(&q)?;
    let Some(best) = found.ranked.first() else {
        let mut out = Output::new(Found::Files(vec![]), "unicorn");
        out.error = Some(format!("{name}: not defined in {path}"));
        return Ok(out);
    };
    let [a, _] = best.candidate.origin.lines().unwrap_or([1, 1]);
    let total = content::read_text(&cwd.join(path))
        .map(|t| t.text.lines().count() as u32)
        .ok();
    Ok(Output::new(
        Found::Content(Content {
            path: Some(path.replace('\\', "/")),
            first_line: a,
            lines: best.candidate.content.lines().map(str::to_owned).collect(),
            total_lines: total,
        }),
        "unicorn",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn only_the_files_a_read_opens_count_as_opened() {
        let tmp = crate::test_util::TempPath::new("run-opened");
        std::fs::create_dir_all(&*tmp).unwrap();
        for name in ["informe.txt", "10", "a.rs"] {
            std::fs::write(tmp.join(name), "x\n").unwrap();
        }
        // el `10` de `-n 10` es un valor, aunque exista un archivo con ese nombre
        assert_eq!(
            read_targets(&s(&["head", "-n", "10", "informe.txt"]), &tmp),
            ["informe.txt"]
        );
        assert_eq!(read_targets(&s(&["cat", "a.rs:3-9"]), &tmp), ["a.rs"]);
        assert_eq!(read_targets(&s(&["cat", "a.rs#Foo"]), &tmp), ["a.rs"]);
        assert!(read_targets(&s(&["rg", "x", "a.rs"]), &tmp).is_empty());
    }

    #[test]
    fn every_command_in_the_skill_is_whitelisted() {
        let text = guide();
        assert!(!text.starts_with("---") && text.starts_with("Tools: "));
        // breve: la inyecta el hook al iniciar cada sesión y puede convivir con la skill
        let tokens = crate::tokens::tokens_for(text.chars().count());
        assert!(tokens < 450, "la guía ocupa {tokens} tokens");
        // la línea `Tools:` lista las herramientas locales; el resto, las que nombra en ejemplos
        let listed = text
            .lines()
            .next()
            .and_then(|line| line.strip_prefix("Tools: "))
            .unwrap()
            .trim_end_matches('.')
            .split(", ");
        let re = regex::Regex::new(r"unicorn ([A-Za-z][A-Za-z-]*)").unwrap();
        let mentioned = re.captures_iter(text).map(|c| c.get(1).unwrap().as_str());
        let named: Vec<&str> = listed.chain(mentioned).collect();
        assert!(named.len() >= 14, "{named:?}");
        for web in ["web", "curl", "Invoke-WebRequest"] {
            assert!(named.contains(&web), "la skill no nombra `{web}`");
        }
        // `recall` es un comando propio de Unicorn, no una herramienta envuelta
        for name in named.into_iter().filter(|n| *n != "recall") {
            assert!(Tool::recognize(name).is_some(), "la skill nombra `{name}`");
        }
        // y la lista blanca entera está en la skill
        for name in COMMANDS {
            assert!(text.contains(name), "falta `{name}` en la skill");
        }
    }

    #[test]
    fn what_the_agent_already_got_goes_last_in_order() {
        let tmp = crate::test_util::TempPath::new("run-demote");
        std::fs::create_dir_all(tmp.join(".git")).unwrap();
        let file = tmp.join("recent.json");
        let mut r = Recent::load_in(&file, &tmp, "a", 120, 100);
        r.remember(Kind::Shown, &s(&["b.rs", "d.rs"]));
        r.save();
        let r = Recent::load_in(&file, &tmp, "a", 120, 130);
        let mut items = s(&["a.rs", "b.rs", "c.rs", "d.rs"]);
        let line = demote(&mut items, String::as_str, Some(&r)).unwrap();
        assert_eq!(items, s(&["a.rs", "c.rs", "b.rs", "d.rs"]));
        assert_eq!(
            line,
            "-- 2 files already shown 30 s ago, now last: b.rs, d.rs
"
        );
        let mut all = s(&["d.rs", "b.rs"]);
        let line = demote(&mut all, String::as_str, Some(&r)).unwrap();
        assert!(line.starts_with("-- no other results than those shown 30 s ago"));
        let mut none = s(&["a.rs"]);
        assert_eq!(demote(&mut none, String::as_str, Some(&r)), None);
        assert_eq!(demote(&mut items, String::as_str, None), None);
    }

    #[test]
    fn patterns_follow_the_tool_parser() {
        let p = |tool: Tool, argv: &[&str]| patterns(tool, &tool.scan(&s(argv)));
        assert_eq!(p(Tool::Rg, &["-e", "a", "-e", "b", "src"]), s(&["a", "b"]));
        assert_eq!(p(Tool::Rg, &["decode", "src"]), s(&["decode"]));
        // un listado o un archivo de patrones: la ruta no es el patrón
        assert!(p(Tool::Rg, &["--files", "src"]).is_empty());
        assert!(p(Tool::Rg, &["-f", "pats.txt", "src"]).is_empty());
        assert_eq!(p(Tool::Grep, &["-r", "-e", "x", "."]), s(&["x"]));
        assert_eq!(p(Tool::GitGrep, &["x"]), s(&["x"]));
        assert_eq!(
            p(Tool::SelectString, &["-Pattern", "a,b", "-Path", "f"]),
            s(&["a", "b"])
        );
        assert_eq!(p(Tool::SelectString, &["foo", "f.txt"]), s(&["foo"]));
        assert_eq!(
            p(Tool::Findstr, &["/c:fn decode", "a.rs"]),
            s(&["fn decode"])
        );
        assert_eq!(p(Tool::Findstr, &["decode", "a.rs"]), s(&["decode"]));
        assert!(p(Tool::Findstr, &["/g:pats.txt", "a.rs"]).is_empty());
    }

    #[test]
    fn a_patterns_file_keeps_the_paths_as_the_scope() {
        let parsed = Tool::Rg.scan(&s(&["-f", "pats.txt", "src"]));
        let scope = builtin::search_scope(Tool::Rg, &parsed).unwrap();
        assert_eq!(scope.roots, s(&["src"]));
        let listing = Tool::Rg.scan(&s(&["--files", "src"]));
        assert_eq!(
            builtin::search_scope(Tool::Rg, &listing).unwrap().roots,
            s(&["src"])
        );
    }

    #[test]
    fn a_listing_or_patterns_file_does_not_get_words_as_pattern() {
        let cwd = std::env::current_dir().unwrap();
        let words = s(&["page bytes"]);
        assert!(words_search(Tool::Rg, &s(&["--files", "src"]), &words, &cwd).is_none());
        assert!(words_search(Tool::Rg, &s(&["-f", "p.txt", "src"]), &words, &cwd).is_none());
    }

    #[test]
    fn words_alone_build_the_pattern() {
        let cwd = std::env::current_dir().unwrap();
        let words = s(&["bm25 k1 b expire"]);
        // sin patrón (y `src` es una ruta que existe): -i -e por palabra y sinónimo
        let v = words_search(Tool::Rg, &s(&["src"]), &words, &cwd).unwrap();
        assert_eq!(&v[..5], &s(&["-i", "-e", "bm25", "-e", "k1"])[..]);
        assert!(v.contains(&"ttl".to_string()), "{v:?}");
        assert!(!v.contains(&"b".to_string()) && v.last().unwrap() == "src");
        // grep recorre la carpeta actual
        let v = words_search(Tool::Grep, &[], &words, &cwd).unwrap();
        assert_eq!((v[0].as_str(), v.last().unwrap().as_str()), ("-r", "."));
        // con patrón no se toca
        assert!(words_search(Tool::Rg, &s(&["decode", "src"]), &words, &cwd).is_none());
        assert!(words_search(Tool::Rg, &s(&["-e", "x"]), &words, &cwd).is_none());
    }

    #[test]
    fn words_without_spaces_are_split_into_the_pattern() {
        let cwd = std::env::current_dir().unwrap();
        // una pregunta en japonés no tiene espacios: van sus palabras, también las de 2 letras
        let words = s(&["認証に失敗したときはどうなる"]);
        let v = words_search(Tool::Rg, &s(&["src"]), &words, &cwd).unwrap();
        assert!(
            v.contains(&"認証".to_string()) && v.contains(&"失敗".to_string()),
            "{v:?}"
        );
        assert!(!v.contains(&words[0]), "{v:?}");
        let v = words_search(Tool::Rg, &s(&["src"]), &s(&["京都"]), &cwd).unwrap();
        assert_eq!(&v[..3], &s(&["-i", "-e", "京都"])[..]);
    }
}
