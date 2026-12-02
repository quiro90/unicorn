//! `unicorn web "consulta"`, `web FUENTE "consulta"`, `web URL ["pregunta"]` y la captura de
//! `curl`/`Invoke-WebRequest`: las páginas informativas pasan por el lector de Unicorn (sin LLM,
//! solo los párrafos que responden); las descargas las hace la herramienta real y se confirman.
use std::path::Path;

use anyhow::Result;

use super::args::{self, Arg};
use super::tool::Tool;
use crate::config::Config;

/// Extensiones que son descargas, no páginas.
const DOWNLOAD_EXTS: &[&str] = &[
    "png",
    "jpg",
    "jpeg",
    "gif",
    "webp",
    "bmp",
    "ico",
    "svg",
    "tif",
    "tiff",
    "avif",
    "heic",
    "mp3",
    "wav",
    "ogg",
    "flac",
    "mp4",
    "mov",
    "avi",
    "mkv",
    "webm",
    "zip",
    "gz",
    "tgz",
    "bz2",
    "xz",
    "7z",
    "rar",
    "tar",
    "zst",
    "exe",
    "msi",
    "dmg",
    "pkg",
    "deb",
    "rpm",
    "apk",
    "appimage",
    "iso",
    "img",
    "bin",
    "dll",
    "so",
    "dylib",
    "jar",
    "war",
    "whl",
    "gguf",
    "safetensors",
    "onnx",
    "pt",
    "pth",
    "ckpt",
    "pdf",
    "docx",
    "xlsx",
    "pptx",
    "woff",
    "woff2",
    "ttf",
    "otf",
    "wasm",
];

/// Una URL apunta a un archivo para descargar, por su extensión.
pub fn looks_like_download(url: &str) -> bool {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    name.rsplit_once('.')
        .is_some_and(|(_, e)| DOWNLOAD_EXTS.contains(&e))
}

/// Lo que pidió `curl`/`Invoke-WebRequest`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Fetch {
    pub url: Option<String>,
    /// Guarda en un archivo (`-o`, `-O`, `--output`, `-OutFile`).
    pub saves: bool,
    /// No es una lectura simple (envía datos, otro método o lee configuración): se ejecuta la
    /// herramienta real tal cual.
    pub sends: bool,
}

/// Lee los argumentos de `curl` o `Invoke-WebRequest`.
pub fn parse_fetch(tool: Tool, parsed: &[Arg]) -> Fetch {
    let mut f = Fetch::default();
    let positional = args::positionals(parsed);
    match tool {
        Tool::Curl => {
            f.url = args::value(parsed, &["--url"])
                .or_else(|| positional.iter().copied().find(|p| p.contains("://")))
                .or(positional.first().copied())
                .map(str::to_owned);
            f.saves = args::has(
                parsed,
                &[
                    "-o",
                    "--output",
                    "-O",
                    "--remote-name",
                    "--remote-name-all",
                    "-J",
                    "--output-dir",
                ],
            );
            let method = args::value(parsed, &["-X", "--request"]).map(str::to_uppercase);
            if args::has(
                parsed,
                &[
                    "-d",
                    "--data",
                    "--data-raw",
                    "--data-binary",
                    "--data-urlencode",
                    "--json",
                    "-F",
                    "--form",
                    "-T",
                    "--upload-file",
                ],
            ) || method.as_deref().is_some_and(|m| m != "GET" && m != "HEAD")
                || args::has(parsed, &["-K", "--config"])
            {
                f.sends = true;
            }
        }
        Tool::InvokeWebRequest => {
            f.url = args::values_ci(parsed, &["-uri"])
                .first()
                .copied()
                .or(positional.first().copied())
                .map(str::to_owned);
            f.saves = !args::values_ci(parsed, &["-outfile"]).is_empty();
            let method = args::values_ci(parsed, &["-method"])
                .first()
                .map(|m| m.to_lowercase());
            if !args::values_ci(parsed, &["-body", "-infile"]).is_empty()
                || method.as_deref().is_some_and(|m| m != "get" && m != "head")
            {
                f.sends = true;
            }
        }
        _ => {}
    }
    f
}

/// La IA pasa la pregunta como texto suelto o con `--words`.
#[cfg(feature = "web")]
fn question(rest: &[String], words: &[String]) -> String {
    rest.iter()
        .chain(words)
        .cloned()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(not(feature = "web"))]
pub fn execute(
    tool: Tool,
    _argv: &[String],
    _words: &[String],
    _weight: &[String],
    _cwd: &Path,
    _config: &Config,
) -> Result<String> {
    Ok(format!(
        "-- error ({}): needs a build with the `web` feature\n",
        tool.name()
    ))
}

#[cfg(feature = "web")]
pub use online::execute;

#[cfg(feature = "web")]
mod online {
    use std::sync::Arc;

    use super::*;
    use crate::model::{Query, Ranked};
    use crate::neural::NeuralOptions;
    use crate::run::exec;
    use crate::run::extract::{json_fields, question_terms};
    use crate::run::strikes::{self, Status};
    use crate::run::words::fold;
    use crate::sources::{
        Document, LocalSource, NetError, Registry, Store, WebReader, default_store, register_web,
        web_presets,
    };
    use crate::tokenize::tokenize;
    use crate::tokens::{chars_for, estimate_tokens};

    /// Páginas que una búsqueda baja y resume.
    const PAGES: usize = 2;
    /// Resultados del nivel 2 de una búsqueda.
    const MORE_RESULTS: usize = 8;
    /// Enlaces relacionados en el pie.
    const RELATED: usize = 3;

    pub fn execute(
        tool: Tool,
        argv: &[String],
        words: &[String],
        _weight: &[String],
        cwd: &Path,
        config: &Config,
    ) -> Result<String> {
        if tool == Tool::Web {
            return web(argv, words, cwd, config);
        }
        let parsed = tool.scan(argv);
        let fetch = parse_fetch(tool, &parsed);
        if fetch.sends {
            return direct(tool, argv, cwd, config);
        }
        let Some(url) = fetch.url.clone() else {
            return Ok(format!("-- error ({}): missing URL\n", tool.name()));
        };
        if fetch.saves || looks_like_download(&url) {
            return download(tool, argv, &url, fetch.saves, cwd, config);
        }
        let q = question(&[], words);
        match read_url(&url, &q, cwd, config) {
            Err(e) if is_not_text(&e) => download(tool, argv, &url, false, cwd, config),
            other => other,
        }
    }

    /// Envíos y otros métodos: la herramienta real tal cual, sin el lector de Unicorn.
    fn direct(tool: Tool, argv: &[String], cwd: &Path, config: &Config) -> Result<String> {
        let (program, args) = match tool {
            Tool::Curl => (exec::locate_any("curl"), argv.to_vec()),
            _ => {
                let parsed = tool.scan(argv);
                let program = exec::locate("pwsh").or_else(|| exec::locate("powershell"));
                let command = crate::run::real::ps_command(tool, &parsed);
                match command {
                    Some(c) => (
                        program,
                        vec![
                            "-NoProfile".into(),
                            "-NonInteractive".into(),
                            "-Command".into(),
                            c,
                        ],
                    ),
                    None => {
                        return Ok(format!(
                            "-- error ({}): invalid parameter name
",
                            tool.name()
                        ));
                    }
                }
            }
        };
        let Some(program) = program else {
            return Ok(format!(
                "-- error ({}): not installed
",
                tool.name()
            ));
        };
        let ran = exec::run(
            &program,
            &args,
            cwd,
            config.run.max_lines,
            config.run.timeout,
        )?;
        Ok(crate::run::page::direct(tool.name(), &ran, &config.output))
    }

    fn is_not_text(e: &anyhow::Error) -> bool {
        e.chain()
            .any(|c| matches!(c.downcast_ref::<NetError>(), Some(NetError::NotText(_))))
    }

    fn web(argv: &[String], words: &[String], cwd: &Path, config: &Config) -> Result<String> {
        let Some(first) = argv.first() else {
            return Ok("-- error (web): missing query or URL\n".into());
        };
        if first.starts_with("http://") || first.starts_with("https://") {
            return read_url(first, &question(&argv[1..], words), cwd, config);
        }
        let names: Vec<&str> = web_presets().map(|(n, _)| n).collect();
        let (sources, query) = if names.contains(&first.to_lowercase().as_str()) && argv.len() > 1 {
            (vec![first.to_lowercase()], question(&argv[1..], words))
        } else {
            let q = question(argv, words);
            (auto_sources(&q), q)
        };
        search(&sources, &query, cwd, config)
    }

    /// Fuente automática por la forma de la consulta.
    pub(super) fn auto_sources(q: &str) -> Vec<String> {
        let lower = q.to_lowercase();
        let has = |w: &[&str]| w.iter().any(|x| lower.contains(x));
        let words: Vec<&str> = lower.split_whitespace().collect();
        let pick = |v: &[&str]| v.iter().map(|s| s.to_string()).collect();
        if has(&[
            "error",
            "exception",
            "panicked",
            "traceback",
            "failed to",
            "cannot find",
            "undefined reference",
            "segmentation fault",
        ]) || q.contains("E0")
        {
            return pick(&["stackoverflow", "ddg"]);
        }
        if has(&["crate ", "cargo ", "crates.io"]) || words.first() == Some(&"crate") {
            return pick(&["crates", "ddg"]);
        }
        if has(&["npm ", "node ", "package.json"]) || q.starts_with('@') {
            return pick(&["npm", "ddg"]);
        }
        if has(&["pip ", "pypi", "python package"]) {
            return pick(&["pypi", "ddg"]);
        }
        if has(&["release", "issue", "github", "pull request", "changelog"])
            || words.iter().any(|w| {
                let parts: Vec<&str> = w.split('/').collect();
                parts.len() == 2 && parts.iter().all(|p| !p.is_empty())
            })
        {
            return pick(&["github", "ddg"]);
        }
        if has(&["paper", "arxiv"]) {
            return pick(&["arxiv", "ddg"]);
        }
        pick(&["ddg", "github"])
    }

    fn store() -> Arc<Store> {
        Arc::new(
            Store::open_default()
                .unwrap_or_else(|_| Store::open(Path::new(":memory:")).expect("caché en memoria")),
        )
    }

    /// Mensaje de la etapa: `-- {summary}:`.
    fn header(summary: &str) -> String {
        format!("-- {summary}:\n")
    }

    /// `STOP:` al final si se llegó al tope de strikes.
    fn push_stop(out: &mut String, tally: &strikes::Tally) {
        if let Some(stop) = crate::run::page::stop_line(tally) {
            out.push_str(&stop);
            out.push('\n');
        }
    }

    /// Extractos de un documento dentro de `tokens`; con JSON y claves nombradas, solo esas.
    fn summarize(
        doc: &Document,
        q: &str,
        tokens: usize,
    ) -> (Vec<String>, super::super::extract::Picked) {
        let terms = question_terms(q);
        if doc.json {
            let raw: Vec<String> = q
                .split([' ', ','])
                .filter(|w| !w.is_empty())
                .map(fold)
                .collect();
            if let Some(fields) = json_fields(&doc.content, &raw) {
                let mut lines = vec![];
                let mut used = 0;
                for l in fields.lines() {
                    used += estimate_tokens(l) + 1;
                    if used > tokens {
                        break;
                    }
                    lines.push(l.to_owned());
                }
                let picked = super::super::extract::Picked {
                    answered: true,
                    ..Default::default()
                };
                return (vec![lines.join("\n")], picked);
            }
        }
        // con 2 o más palabras de la pregunta, el motor semántico (si está) suma párrafos que
        // dicen lo mismo con otras palabras
        let conceptual = terms.len() >= 2;
        let picked = super::super::extract::pick_with(&doc.content, &terms, tokens, |texts| {
            if conceptual {
                crate::neural::similarities(q, texts)
            } else {
                None
            }
        });
        (picked.text.clone(), picked)
    }

    /// Hasta `RELATED` enlaces del mismo sitio cuyo texto o ruta nombra la pregunta.
    fn related(doc: &Document, q: &str) -> Vec<String> {
        let terms = question_terms(q);
        if terms.is_empty() {
            return vec![];
        }
        let host = |u: &str| {
            u.split("://")
                .nth(1)
                .and_then(|r| r.split('/').next())
                .map(str::to_lowercase)
        };
        let own = host(&doc.url);
        let mut scored: Vec<(usize, &str)> = doc
            .links
            .iter()
            .filter(|(_, u)| host(u) == own)
            .filter_map(|(text, u)| {
                let toks = tokenize(&fold(&format!("{text} {u}")));
                let n = terms.iter().filter(|t| toks.contains(t)).count();
                (n > 0).then_some((n, u.as_str()))
            })
            .collect();
        scored.sort_by_key(|s| std::cmp::Reverse(s.0));
        let mut out: Vec<String> = vec![];
        for (_, u) in scored {
            if !out.iter().any(|x| x == u) {
                out.push(u.to_owned());
            }
            if out.len() >= RELATED {
                break;
            }
        }
        out
    }

    fn omitted(doc: &Document, picked: &super::super::extract::Picked) -> Option<String> {
        let mut parts = vec![];
        if doc.images > 0 {
            parts.push(format!("{} images", doc.images));
        }
        if picked.tables_left > 0 {
            parts.push(format!("{} tables", picked.tables_left));
        }
        if picked.code_left > 0 {
            parts.push(format!("{} code blocks", picked.code_left));
        }
        (!parts.is_empty()).then(|| format!("-- omitted: {}", parts.join(", ")))
    }

    /// Pie dentro de `footer_tokens`: lo omitido, otras secciones y enlaces relacionados.
    fn footer(lines: Vec<String>, footer_tokens: usize) -> String {
        let budget = chars_for(footer_tokens.max(10));
        let mut out = String::new();
        for l in lines {
            let l = if l.chars().count() > budget {
                l.chars().take(budget).collect::<String>() + "…"
            } else {
                l
            };
            if out.chars().count() + l.chars().count() > budget && !out.is_empty() {
                break;
            }
            out.push_str(&l);
            out.push('\n');
        }
        out
    }

    fn read_url(url: &str, q: &str, cwd: &Path, config: &Config) -> Result<String> {
        let reader = WebReader::new(store(), &config.web);
        let doc = reader.read(url)?;
        let limits = &config.web.limits;
        let (text, picked) = summarize(&doc, q, limits.content_tokens);
        let status = if q.trim().is_empty() || picked.answered {
            Status::Ok
        } else {
            Status::Weak
        };
        let tally = strikes::record(cwd, status, &config.strikes);
        Ok(page(&doc, q, &text, &picked, &tally, limits.footer_tokens))
    }

    /// La página de `web URL` ya resumida: cabecera, extractos, avisos y pie.
    fn page(
        doc: &Document,
        q: &str,
        text: &[String],
        picked: &super::super::extract::Picked,
        tally: &strikes::Tally,
        footer_tokens: usize,
    ) -> String {
        let url = &doc.url;
        let summary = match doc.title.as_deref().filter(|t| !t.is_empty() && t != url) {
            Some(title) => format!("{title} — {url} (web)"),
            None => format!("{url} (web)"),
        };
        let mut out = header(&summary);
        if text.is_empty() {
            out.push_str("(no readable text: the page is built with JavaScript or is empty)\n");
        }
        for t in text {
            out.push_str(t);
            out.push_str("\n\n");
        }
        for w in &doc.warnings {
            out.push_str(&format!("NOTE: {w}\n"));
        }
        let mut foot = vec![];
        if !picked.other_sections.is_empty() && !q.trim().is_empty() {
            foot.push(format!(
                "-- other sections: {}",
                picked.other_sections.join(" · ")
            ));
        }
        foot.extend(omitted(doc, picked));
        let rel = related(doc, q);
        if !rel.is_empty() {
            foot.push(format!("-- related: {}", rel.join(" · ")));
        }
        out.push_str(&footer(foot, footer_tokens));
        push_stop(&mut out, tally);
        out
    }

    fn search(sources: &[String], q: &str, cwd: &Path, config: &Config) -> Result<String> {
        let store = store();
        let mut registry = Registry::new();
        register_web(
            &mut registry,
            Arc::clone(&store),
            &config.web,
            default_store().as_ref(),
        )?;
        let mut query = Query::new(q);
        query.paths.clear();
        query.web = sources.to_vec();
        let local = Arc::new(LocalSource::new(NeuralOptions::default()));
        let found = registry.retrieve(&query, local)?;
        let used: Vec<String> = found
            .sources
            .iter()
            .map(|s| match &s.error {
                Some(e) => format!("{} ✗ {e}", s.name),
                None => s.name.clone(),
            })
            .collect();
        let ranked: Vec<&Ranked> = found.ranked.iter().collect();
        if ranked.is_empty() {
            let tally = strikes::record(cwd, Status::Empty, &config.strikes);
            let mut out = format!("-- no results ({})\n", used.join(", "));
            push_stop(&mut out, &tally);
            return Ok(out);
        }
        // las mejores páginas se bajan y se resumen; el resto va como lista
        let reader = WebReader::new(Arc::clone(&store), &config.web);
        let limits = &config.web.limits;
        let mut body = String::new();
        let mut read = 0;
        let mut answered = false;
        let mut foot = vec![];
        let mut listed_from = 0;
        for (i, r) in ranked.iter().enumerate() {
            if read >= PAGES {
                break;
            }
            listed_from = i + 1;
            let url = r.candidate.origin.path().to_owned();
            if looks_like_download(&url) {
                continue;
            }
            let share = if read == 0 {
                limits.content_tokens * 2 / 3
            } else {
                limits.content_tokens / 3
            };
            let Ok(doc) = reader.read(&url) else { continue };
            let (text, picked) = summarize(&doc, q, share);
            if text.is_empty() {
                continue;
            }
            answered |= picked.answered;
            let title = r
                .candidate
                .symbol
                .clone()
                .or(doc.title.clone())
                .unwrap_or_default();
            body.push_str(&format!("[{}] {title} — {url}\n", read + 1));
            for t in &text {
                body.push_str(t);
                body.push_str("\n\n");
            }
            if read == 0 {
                foot.extend(omitted(&doc, &picked));
                let rel = related(&doc, q);
                if !rel.is_empty() {
                    foot.push(format!("-- related: {}", rel.join(" · ")));
                }
            }
            read += 1;
        }
        let rest: Vec<&&Ranked> = ranked.iter().skip(listed_from).take(MORE_RESULTS).collect();
        if !rest.is_empty() {
            if read > 0 {
                body.push_str("-- low relevance:\n");
            }
            for r in rest {
                let c = &r.candidate;
                let line: String = c
                    .content
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .chars()
                    .take(110)
                    .collect();
                body.push_str(&format!(
                    "- {} — {}{}\n",
                    c.symbol.as_deref().unwrap_or(""),
                    c.origin.path(),
                    if line.is_empty() {
                        String::new()
                    } else {
                        format!(" — {line}")
                    }
                ));
            }
        }
        let status = if read == 0 || answered {
            Status::Ok
        } else {
            Status::Weak
        };
        let tally = strikes::record(cwd, status, &config.strikes);
        // las páginas leídas son la etapa alta; sin ninguna, la lista es todo
        let mut out = if read > 0 {
            header(&format!(
                "high relevance ({read} of {} results read, {})",
                ranked.len(),
                used.join(", ")
            ))
        } else {
            header(&format!("{} results ({})", ranked.len(), used.join(", ")))
        };
        out.push_str(&body);
        out.push_str(&footer(foot, limits.footer_tokens));
        push_stop(&mut out, &tally);
        Ok(out)
    }

    /// La descarga la hace la herramienta real (sin shell); Unicorn comprueba el archivo y lo
    /// confirma en una línea.
    fn download(
        tool: Tool,
        argv: &[String],
        url: &str,
        saves: bool,
        cwd: &Path,
        config: &Config,
    ) -> Result<String> {
        let name = url
            .split(['?', '#'])
            .next()
            .unwrap_or(url)
            .rsplit('/')
            .next()
            .filter(|n| !n.is_empty())
            .unwrap_or("download")
            .to_owned();
        let (program, args, target) = match tool {
            Tool::Curl => {
                let program = exec::locate_any("curl");
                let mut args = argv.to_vec();
                let parsed = tool.scan(argv);
                let target = args::value(&parsed, &["-o", "--output"]).map(str::to_owned);
                if !saves {
                    args.insert(0, "-O".into());
                }
                if !args::has(&parsed, &["-L", "--location"]) {
                    args.insert(0, "-L".into());
                }
                if !args::has(&parsed, &["-f", "--fail"]) {
                    args.insert(0, "-f".into());
                }
                (program, args, target.unwrap_or(name))
            }
            _ => {
                let parsed = tool.scan(argv);
                let target = args::values_ci(&parsed, &["-outfile"])
                    .first()
                    .map(|s| s.to_string())
                    .unwrap_or(name);
                let program = exec::locate("pwsh").or_else(|| exec::locate("powershell"));
                let command = format!(
                    "Invoke-WebRequest -Uri {} -OutFile {} -UseBasicParsing",
                    exec::ps_quote(url),
                    exec::ps_quote(&target)
                );
                (
                    program,
                    vec![
                        "-NoProfile".into(),
                        "-NonInteractive".into(),
                        "-Command".into(),
                        command,
                    ],
                    target,
                )
            }
        };
        let Some(program) = program else {
            return Ok(format!(
                "-- error ({}): not installed, the file was not downloaded\n",
                tool.name()
            ));
        };
        let ran = exec::run(
            &program,
            &args,
            cwd,
            200,
            config.run.timeout.max(std::time::Duration::from_secs(120)),
        )?;
        let path = cwd.join(&target);
        match std::fs::metadata(&path) {
            Ok(meta) if meta.is_file() && ran.code == Some(0) => Ok(format!(
                "-- downloaded: {} ({}, {})\n",
                target.replace('\\', "/"),
                crate::files::human_size(meta.len()),
                mime_of(&target)
            )),
            _ => {
                let err = ran.stderr.trim();
                Ok(format!(
                    "-- error ({}): did not download {url}\n{}\n",
                    tool.name(),
                    if err.is_empty() {
                        "(no file was written)"
                    } else {
                        err
                    }
                ))
            }
        }
    }

    /// Tipo aproximado por la extensión, para la confirmación.
    fn mime_of(name: &str) -> String {
        let ext = name.rsplit_once('.').map_or("", |(_, e)| e).to_lowercase();
        match ext.as_str() {
            "png" | "gif" | "webp" | "bmp" | "avif" => format!("image/{ext}"),
            "jpg" | "jpeg" => "image/jpeg".into(),
            "svg" => "image/svg+xml".into(),
            "pdf" => "application/pdf".into(),
            "zip" => "application/zip".into(),
            "gz" | "tgz" => "application/gzip".into(),
            "json" => "application/json".into(),
            "" => "file".into(),
            e => format!("{e} file"),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::sources::extract::convert;

        /// Página guardada (sin red): texto que responde, ruido, imágenes, tabla y enlaces.
        const SAVED: &str = r#"<html><head><title>Speculative decoding</title></head><body>
<nav><a href="/">Home</a></nav>
<h1>Speculative decoding</h1>
<p>Speculative decoding uses a small draft model to propose tokens that the large model verifies in one pass.</p>
<img src="a.png"><img src="b.png">
<h2>History</h2>
<p>The project started in 2019 with a different goal and later moved to a new home.</p>
<table><tr><td>model</td><td>speed</td></tr><tr><td>a</td><td>1</td></tr></table>
<p>See also <a href="/docs/draft-model">draft model tuning</a> and <a href="https://other.dev/draft">elsewhere</a>.</p>
</body></html>"#;

        fn doc(url: &str) -> Document {
            let e = convert(SAVED.to_owned(), true);
            let links = e
                .links
                .iter()
                .filter_map(|(t, h)| {
                    crate::sources::web::reader::absolute_url(url, h).map(|u| (t.clone(), u))
                })
                .collect();
            Document {
                url: url.to_owned(),
                title: e.title,
                content: e.markdown,
                warnings: vec![],
                images: e.images,
                links,
                json: false,
            }
        }

        #[test]
        fn a_saved_page_answers_within_limits_and_reports_what_it_left() {
            let d = doc("https://site.dev/spec");
            let q = "draft model verifies tokens";
            // presupuesto chico: entra el párrafo que responde, no la historia ni la tabla
            let (text, picked) = summarize(&d, q, 50);
            let tally = strikes::Tally {
                status: Status::Ok,
                streak: 0,
                limit: 0,
            };
            let out = page(&d, q, &text, &picked, &tally, 50);
            assert!(
                out.starts_with("-- Speculative decoding — https://site.dev/spec (web):\n"),
                "{out}"
            );
            assert!(out.contains("draft model to propose tokens"), "{out}");
            assert!(!out.contains("started in 2019"), "{out}");
            assert!(out.contains("-- omitted: 2 images, 1 tables"), "{out}");
            // solo enlaces del mismo sitio que nombran la pregunta
            assert!(
                out.contains("-- related: https://site.dev/docs/draft-model"),
                "{out}"
            );
            assert!(!out.contains("other.dev"), "{out}");
            assert!(estimate_tokens(&out) <= 50 + 50 + 30, "{out}");
            // sin título, la URL no se repite
            let mut untitled = d.clone();
            untitled.title = None;
            let out = page(&untitled, q, &text, &picked, &tally, 50);
            assert!(
                out.starts_with("-- https://site.dev/spec (web):\n"),
                "{out}"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn downloads_are_detected_by_flags_and_extension() {
        let f = parse_fetch(
            Tool::Curl,
            &Tool::Curl.scan(&s(&["-sLO", "https://x.dev/logo.png"])),
        );
        assert!(f.saves);
        assert_eq!(f.url.as_deref(), Some("https://x.dev/logo.png"));
        let page = parse_fetch(
            Tool::Curl,
            &Tool::Curl.scan(&s(&["-s", "https://x.dev/docs"])),
        );
        assert!(!page.saves && !page.sends);
        assert!(looks_like_download("https://x.dev/a/model.gguf?download=1"));
        assert!(!looks_like_download("https://x.dev/a/guide.html"));
        let iwr = parse_fetch(
            Tool::InvokeWebRequest,
            &Tool::InvokeWebRequest.scan(&s(&["-Uri", "https://x.dev/a.zip", "-OutFile", "a.zip"])),
        );
        assert!(iwr.saves);
    }

    #[test]
    fn sending_data_goes_to_the_real_tool() {
        let sends = |a: &[&str]| parse_fetch(Tool::Curl, &Tool::Curl.scan(&s(a))).sends;
        assert!(sends(&["-d", "x=1", "https://x.dev"]));
        assert!(sends(&["--json", "{}", "https://x.dev"]));
        assert!(sends(&["-X", "POST", "https://x.dev"]));
        assert!(sends(&["-K", "cfg", "https://x.dev"]));
        assert!(!sends(&["-X", "GET", "https://x.dev"]));
        let iwr = parse_fetch(
            Tool::InvokeWebRequest,
            &Tool::InvokeWebRequest.scan(&s(&["-Uri", "https://x.dev", "-Method", "Post"])),
        );
        assert!(iwr.sends);
    }

    #[cfg(feature = "web")]
    #[test]
    fn sources_are_chosen_by_the_shape_of_the_query() {
        let a = |q: &str| online::auto_sources(q)[0].clone();
        assert_eq!(a("error[E0499]: cannot borrow"), "stackoverflow");
        assert_eq!(a("ggml-org/llama.cpp latest release"), "github");
        assert_eq!(a("how does speculative decoding work"), "ddg");
        assert_eq!(a("crate for toml parsing"), "crates");
    }
}
