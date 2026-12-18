//! Lo que sale a la red: búsquedas, lectura de páginas y descargas.
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use super::*;
use crate::budget::keep_if_smaller;
use crate::distill::{self, Doc, Kind, Picked, pick_with, question_terms};
use crate::model::{Query, normalize_url};
use crate::neural::NeuralOptions;
use crate::run::exec;
use crate::run::strikes::{self, Status};
use crate::sources::apis::Apis;
use crate::sources::web::json::json_fields;
use crate::sources::{
    Client, Document, LocalSource, NetError, Penalties, Registry, Store, WebLogContext,
    WebLogEntry, WebReader, answers, default_store, register_web_with_log,
};
use crate::tokenize::{fold, fold_tokens};
use crate::tokens::{chars_for, estimate_tokens};

/// Enlaces relacionados en el pie.
const RELATED: usize = 3;

pub fn execute(
    tool: Tool,
    argv: &[String],
    words: &[String],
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
    match read_url(&url, &q, cwd, config, false) {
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
            match crate::run::real::ps_command(tool, &parsed) {
                Some(c) => (exec::powershell(), exec::ps_args(c)),
                None => {
                    return Ok(format!(
                        "-- error ({}): invalid parameter name\n",
                        tool.name()
                    ));
                }
            }
        }
    };
    let Some(program) = program else {
        return Ok(format!("-- error ({}): not installed\n", tool.name()));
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
        return read_url(first, &question(&argv[1..], words), cwd, config, true);
    }
    search(&question(argv, words), cwd, config)
}

/// Anota para las estadísticas lo que habrían dado las páginas leídas sin reducir.
fn note_web(chars: usize) {
    crate::stats::note_raw(crate::stats::Kind::Web, chars);
}

/// Caché de fuentes. `open_default` ya cae a una base en memoria: solo falla si tampoco puede
/// abrir esa.
fn store() -> Arc<Store> {
    Arc::new(Store::open_default().expect("caché en memoria"))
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

/// Extractos de un documento dentro de `tokens` (en `Picked::text`); con JSON y claves
/// nombradas, solo esas.
fn summarize(doc: &Document, q: &str, tokens: usize) -> Picked {
    if doc.json {
        let raw: Vec<String> = q
            .split([' ', ','])
            .filter(|w| !w.is_empty())
            .map(fold)
            .collect();
        if let Some(fields) = json_fields(&doc.content, &raw) {
            let excerpt = json_excerpt(&fields, tokens);
            return Picked {
                answered: excerpt.is_some(),
                text: vec![excerpt.unwrap_or_default()],
                ..Default::default()
            };
        }
    }
    let page = Doc::from_markdown(&doc.content, &doc.anchors);
    pick(&page, q, tokens)
}

/// Como [`summarize`], y con `URL#ancla` solo esa sección (entera, o lo que responde a la
/// pregunta). Si la página no tiene el ancla, devuelve además el aviso, y sin pregunta el
/// índice: no el comienzo de la página como si fuera la sección.
fn summarize_page(doc: &Document, q: &str, tokens: usize) -> (Picked, Option<String>) {
    let Some(wanted) = fragment(&doc.url).filter(|_| !doc.json) else {
        return (summarize(doc, q, tokens), None);
    };
    let page = Doc::from_markdown(&doc.content, &doc.anchors);
    let asked = !question_terms(q).is_empty();
    let section =
        known_anchor(&page, &doc.anchors, wanted).and_then(|a| distill::section(&page, a));
    match section {
        Some(section) if asked => (pick(&section, q, tokens), None),
        Some(section) => (distill::whole(&section, tokens), None),
        None => {
            let picked = if asked {
                pick(&page, q, tokens)
            } else {
                distill::index(&page)
            };
            (picked, Some(format!("#{wanted} is not on this page")))
        }
    }
}

/// Lo que de `page` responde a `q`. Blink multilingüe: la similitud con la pregunta (también
/// en otro idioma) y los vectores de los bloques (temas, repetidos e importancia general).
fn pick(page: &Doc, q: &str, tokens: usize) -> Picked {
    pick_with(page, &question_terms(q), tokens, |texts| {
        crate::neural::embed(crate::neural::Model::Text, q, texts)
    })
}

/// Los campos pedidos de un JSON dentro de `tokens`: líneas enteras mientras entran y, si ni la
/// primera entra, su comienzo marcado como cortado. `None` si no queda nada que entregar: la
/// respuesta no puede contar como respondida con texto vacío.
fn json_excerpt(fields: &str, tokens: usize) -> Option<String> {
    let mut lines = vec![];
    let mut used = 0;
    for l in fields.lines() {
        used += estimate_tokens(l) + 1;
        if used > tokens {
            break;
        }
        lines.push(l);
    }
    if !lines.is_empty() {
        return Some(lines.join("\n"));
    }
    let first = fields.lines().next()?;
    // un lugar para la marca de corte
    let room = chars_for(tokens.saturating_sub(1));
    (room > 0).then(|| crate::tokens::clip(first, room))
}

/// El ancla con que la página conoce la sección pedida: la misma o, si `wanted` es el `id` del
/// contenedor de una sección (`#section-10.2.3` en los RFC), la de su título.
fn known_anchor<'a>(
    page: &'a Doc,
    anchors: &[(String, String)],
    wanted: &'a str,
) -> Option<&'a str> {
    let headings = || page.blocks.iter().filter(|b| b.kind == Kind::Heading);
    if headings().any(|b| b.anchor.as_deref() == Some(wanted)) {
        return Some(wanted);
    }
    let (title, _) = anchors.iter().find(|(_, id)| id == wanted)?;
    headings()
        .find(|b| b.heading() == Some(title.as_str()))?
        .anchor
        .as_deref()
}

/// El ancla de una URL (`…#install` → `install`).
fn fragment(url: &str) -> Option<&str> {
    url.split_once('#')
        .map(|(_, f)| f)
        .filter(|f| !f.is_empty())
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
            let toks = fold_tokens(&format!("{text} {u}"));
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

/// Pie de una página leída: lo omitido y los enlaces relacionados.
fn page_foot(doc: &Document, picked: &Picked, q: &str) -> Vec<String> {
    let mut foot: Vec<String> = omitted(doc, picked).into_iter().collect();
    let rel = related(doc, q);
    if !rel.is_empty() {
        foot.push(format!("-- related: {}", rel.join(" · ")));
    }
    foot
}

fn omitted(doc: &Document, picked: &Picked) -> Option<String> {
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
    let mut used = 0;
    for l in lines {
        let l = if l.chars().count() > budget {
            crate::tokens::clip(&l, budget)
        } else {
            l
        };
        let len = l.chars().count();
        if used + len > budget && !out.is_empty() {
            break;
        }
        used += len + 1;
        out.push_str(&l);
        out.push('\n');
    }
    out
}

fn web_log_context(config: &Config) -> WebLogContext {
    WebLogContext {
        agent: crate::agent::name().unwrap_or_default(),
        limit: config.web.limits.log_limit,
    }
}

fn direct_error_code(err: &anyhow::Error) -> String {
    for cause in err.chain() {
        if let Some(net) = cause.downcast_ref::<NetError>() {
            return match net {
                NetError::Timeout => "timeout".to_owned(),
                NetError::RateLimited { .. } => "busy".to_owned(),
                NetError::Status { code, .. } => format!("http_{code}"),
                NetError::Blocked { .. } => "blocked".to_owned(),
                NetError::NotText(_) => "not_text".to_owned(),
                NetError::Other(_) => "failed".to_owned(),
            };
        }
    }
    "failed".to_owned()
}

fn read_url(url: &str, q: &str, cwd: &Path, config: &Config, log_not_text: bool) -> Result<String> {
    let store = store();
    let log = web_log_context(config);
    let reader = WebReader::new(Arc::clone(&store), &config.web);
    let started = Instant::now();
    let read = reader.read(url);
    let ms = started.elapsed().as_millis() as u64;
    let mut doc = match read {
        Ok(doc) => {
            log.record(
                &store,
                WebLogEntry {
                    query: q.to_owned(),
                    url: url.to_owned(),
                    provider: "direct".to_owned(),
                    ms,
                    chars: doc.content.chars().count(),
                    ..Default::default()
                },
            );
            doc
        }
        Err(err) => {
            if log_not_text || !is_not_text(&err) {
                let code = direct_error_code(&err);
                log.record(
                    &store,
                    WebLogEntry {
                        query: q.to_owned(),
                        url: url.to_owned(),
                        provider: "direct".to_owned(),
                        error: code,
                        ms,
                        ..Default::default()
                    },
                );
            }
            return Err(err);
        }
    };
    note_web(doc.content.chars().count());
    // el lector baja la página sin el ancla; la reducción la usa para leer solo esa sección
    if let Some(anchor) = fragment(url) {
        doc.url = format!("{}#{anchor}", doc.url);
    }
    let limits = &config.web.limits;
    let (mut picked, warning) = summarize_page(&doc, q, config.output.max_tokens);
    doc.warnings.extend(warning);
    let text = std::mem::take(&mut picked.text);
    let status = if q.trim().is_empty() || picked.answered {
        Status::Ok
    } else {
        Status::Weak
    };
    let tally = strikes::record(cwd, status, &config.strikes);
    let rendered = page(&doc, q, &text, &picked, &tally, limits.footer_tokens);
    Ok(prefer_clean_original(
        &doc,
        rendered,
        &tally,
        config.output.max_tokens,
    ))
}

/// Una página guardada en disco, resumida como `web URL "pregunta"` pero sin red ni strikes:
/// para medir la extracción con páginas fijas (`unicorn admin page`).
pub fn saved_page(url: &str, html: String, q: &str, config: &Config) -> String {
    let mut doc = crate::sources::html_document(url, html);
    let limits = &config.web.limits;
    let (mut picked, warning) = summarize_page(&doc, q, config.output.max_tokens);
    doc.warnings.extend(warning);
    let text = std::mem::take(&mut picked.text);
    let tally = strikes::Tally::NEUTRAL;
    let rendered = page(&doc, q, &text, &picked, &tally, limits.footer_tokens);
    prefer_clean_original(&doc, rendered, &tally, config.output.max_tokens)
}

/// Invariante «nunca más pesado que el original»: en una lectura de página completa sin avisos
/// ni ancla, si el resultado destilado + pie pesa más que el Markdown limpio original (y este
/// cabe en `max_tokens`), entrega el Markdown limpio original.
fn prefer_clean_original(
    doc: &Document,
    rendered: String,
    tally: &strikes::Tally,
    max_tokens: usize,
) -> String {
    if fragment(&doc.url).is_some() || !doc.warnings.is_empty() || doc.content.trim().is_empty() {
        return rendered;
    }
    let raw_chars = doc.content.chars().count();
    if crate::tokens::tokens_for(raw_chars) > max_tokens {
        return rendered;
    }
    keep_if_smaller(rendered, raw_chars, || {
        let mut original = format!("{}\n", doc.content.trim_end());
        if let Some(stop) = super::super::page::stop_line(tally) {
            original.push_str(&stop);
            original.push('\n');
        }
        original
    })
}

/// Los bloques de una página guardada, tal como los puntúa la extracción (calibración).
pub fn saved_page_blocks(url: &str, html: String) -> Vec<String> {
    let doc = crate::sources::html_document(url, html);
    Doc::from_markdown(&doc.content, &doc.anchors)
        .blocks
        .into_iter()
        .map(|b| b.text)
        .collect()
}

/// La página de `web URL` ya resumida: cabecera, extractos, avisos y pie.
fn page(
    doc: &Document,
    q: &str,
    text: &[String],
    picked: &Picked,
    tally: &strikes::Tally,
    footer_tokens: usize,
) -> String {
    let url = &doc.url;
    let summary = match doc.title.as_deref().filter(|t| !t.is_empty() && t != url) {
        Some(title) => format!("{title} — {url} (web)"),
        None => format!("{url} (web)"),
    };
    let mut out = header(&summary);
    if text.is_empty() && picked.other_sections.is_empty() {
        out.push_str("(no readable text: the page is empty or built with JavaScript)\n");
    }
    for t in text {
        out.push_str(t);
        out.push_str("\n\n");
    }
    for w in &doc.warnings {
        out.push_str(&format!("NOTE: {w}\n"));
    }
    let mut foot = vec![];
    // sin pregunta las secciones se ven solas, salvo que no haya salido texto: entonces el
    // índice es lo único que orienta
    if !picked.other_sections.is_empty() && (!q.trim().is_empty() || text.is_empty()) {
        foot.push(format!(
            "-- other sections: {}",
            picked.other_sections.join(" · ")
        ));
    }
    foot.extend(page_foot(doc, picked, q));
    out.push_str(&footer(foot, footer_tokens));
    push_stop(&mut out, tally);
    out
}

/// Similitud (Blink multilingüe) por debajo de la cual un resultado que no comparte ninguna palabra con
/// la pregunta se descarta como ajeno.
const UNRELATED_SIMILARITY: f32 = 0.2;
/// Páginas de más que se intentan leer por si alguna no tiene texto.
const SPARE_READS: usize = 2;

/// Un resultado del WSM ya ordenado.
struct Hit {
    title: String,
    url: String,
    line: String,
}

/// Lo que devuelve el WSM: los mejores con extracto y las sugerencias, listos para mostrar.
pub(super) struct Wsm {
    /// `[n] título — URL` y sus extractos.
    pub top: String,
    /// `- título — URL — línea`.
    pub more: String,
    /// Resultados útiles (sin los ajenos ni los excluidos).
    pub results: usize,
    /// Páginas con extracto.
    pub read: usize,
    /// Alguna página respondió la pregunta.
    pub answered: bool,
    /// Motores consultados (con su error, si falló).
    pub used: Vec<String>,
    /// Pie de la primera página: lo omitido y los enlaces relacionados.
    pub foot: Vec<String>,
    /// Caracteres de las páginas con extracto, enteras (el crudo de las estadísticas).
    pub raw_chars: usize,
}

/// Lo que juntó el WSM antes de armar la salida: resultados ordenados y páginas leídas.
struct Gathered {
    hits: Vec<Hit>,
    read: Vec<(String, Document)>,
    used: Vec<String>,
}

/// Motor web propio: busca en los motores registrados (gratuitos en paralelo; los de pago, de
/// a uno), une por URL, ordena por relevancia con Blink y léxico, descarta lo ajeno y lee las
/// `reads` mejores páginas en paralelo.
fn gather(
    q: &str,
    reads: usize,
    config: &Config,
    apis: &Apis,
    store: Arc<Store>,
    log: &WebLogContext,
) -> Result<Gathered> {
    let mut registry = Registry::new();
    register_web_with_log(
        &mut registry,
        &Client::new(Arc::clone(&store)),
        Arc::clone(&store),
        &config.web,
        default_store().as_ref(),
        apis,
        log,
    )?;
    let mut query = Query::new(q);
    query.paths.clear();
    // todas las registradas (las que piden key, solo con key)
    query.web = registry
        .sources(crate::sources::SourceKind::Web)
        .map(|s| s.name().to_owned())
        .collect();
    let local = Arc::new(LocalSource::new(NeuralOptions::default()));
    let found = registry.retrieve(&query, local)?;
    let used = found
        .sources
        .iter()
        .map(|s| match &s.error {
            Some(e) => format!("{} ✗ {e}", s.name),
            None => s.name.clone(),
        })
        .collect();
    let hits: Vec<Hit> = found
        .ranked
        .iter()
        .map(|r| {
            let c = &r.candidate;
            Hit {
                title: c.symbol.clone().unwrap_or_default(),
                url: c.origin.path().to_owned(),
                line: c.content.lines().next().unwrap_or_default().to_owned(),
            }
        })
        .collect();
    let sims = crate::neural::similarities(crate::neural::Model::Text, q, &hit_texts(&hits));
    let hits = by_relevance(q, hits, sims);

    let reader = WebReader::new(Arc::clone(&store), &config.web);
    let urls: Vec<String> = hits
        .iter()
        .filter(|h| !looks_like_download(&h.url))
        .take(reads)
        .map(|h| h.url.clone())
        .collect();
    let docs: Vec<Option<Document>> = std::thread::scope(|scope| {
        let handles: Vec<_> = urls
            .iter()
            .map(|url| scope.spawn(|| reader.read(url).ok()))
            .collect();
        handles
            .into_iter()
            .map(|t| t.join().ok().flatten())
            .collect()
    });
    let read = urls
        .into_iter()
        .zip(docs)
        .filter_map(|(u, d)| Some((u, d?)))
        .collect();
    Ok(Gathered { hits, read, used })
}

/// El WSM armado: sin las URLs de `exclude` (las que ya citó una API), `top` con extracto
/// (`tokens` entre todas) y `suggestions` en una línea.
fn assemble(
    q: &str,
    gathered: Gathered,
    exclude: &[String],
    top: usize,
    suggestions: usize,
    tokens: usize,
) -> Wsm {
    let hits = without(gathered.hits, exclude);
    // solo las páginas leídas que siguen entre los resultados (no las que ya citó la API)
    let read: Vec<(String, Document)> = gathered
        .read
        .into_iter()
        .filter(|(u, _)| hits.iter().any(|h| h.url == *u))
        .collect();
    let mut out = compose(q, &hits, &read, top, suggestions, tokens);
    out.used = gathered.used;
    out
}

/// Sin las URLs de `exclude` (comparadas normalizadas).
fn without(hits: Vec<Hit>, exclude: &[String]) -> Vec<Hit> {
    let excluded: Vec<String> = exclude.iter().map(|u| normalize_url(u)).collect();
    hits.into_iter()
        .filter(|h| !excluded.contains(&normalize_url(&h.url)))
        .collect()
}

/// Texto de cada resultado para medir su relevancia: título, línea y URL.
fn hit_texts(hits: &[Hit]) -> Vec<String> {
    hits.iter()
        .map(|h| format!("{} {} {}", h.title, h.line, h.url))
        .collect()
}

/// Arma el top con extractos (las páginas de `read`, en el orden de `hits`, hasta `top`) y las
/// sugerencias (los siguientes, sin repetir, hasta `suggestions`).
fn compose(
    q: &str,
    hits: &[Hit],
    read: &[(String, Document)],
    top: usize,
    suggestions: usize,
    tokens: usize,
) -> Wsm {
    let mut out = Wsm {
        top: String::new(),
        more: String::new(),
        results: hits.len(),
        read: 0,
        answered: false,
        used: vec![],
        foot: vec![],
        raw_chars: 0,
    };
    let mut shown: Vec<&str> = vec![];
    // un párrafo que ya salió en un resultado anterior no se repite en los siguientes
    let mut seen: HashSet<String> = HashSet::new();
    for hit in hits {
        if out.read >= top {
            break;
        }
        let Some((_, doc)) = read.iter().find(|(u, _)| *u == hit.url) else {
            continue;
        };
        // la primera página se lleva el doble que las demás
        let share = if out.read == 0 {
            tokens * 2 / (top + 1)
        } else {
            tokens / (top + 1)
        };
        // un resultado con `#ancla` se lee como `web URL#ancla`; el aviso es de la página
        let (mut picked, _) = summarize_page(doc, q, share.max(1));
        let text = std::mem::take(&mut picked.text);
        let text: Vec<String> = text
            .into_iter()
            .filter(|t| t.starts_with("## ") || seen.insert(fold(t).split_whitespace().collect()))
            .collect();
        if text.iter().all(|t| t.starts_with("## ")) {
            continue;
        }
        out.answered |= picked.answered;
        let title = Some(hit.title.clone())
            .filter(|t| !t.is_empty())
            .or(doc.title.clone())
            .unwrap_or_default();
        out.top
            .push_str(&format!("[{}] {title} — {}\n", out.read + 1, hit.url));
        for t in &text {
            out.top.push_str(t);
            out.top.push_str("\n\n");
        }
        if out.read == 0 {
            out.foot.extend(page_foot(doc, &picked, q));
        }
        shown.push(&hit.url);
        out.read += 1;
        out.raw_chars += doc.content.chars().count();
    }
    for h in hits
        .iter()
        .filter(|h| !shown.contains(&h.url.as_str()))
        .take(suggestions)
    {
        let line: String = h.line.chars().take(110).collect();
        out.more.push_str(&format!("- {} — {}", h.title, h.url));
        if !line.is_empty() {
            out.more.push_str(&format!(" — {line}"));
        }
        out.more.push('\n');
    }
    out
}

/// Ordena por relevancia a la pregunta: el orden de los motores, las palabras de la pregunta
/// que aparecen y, si está el modelo, la similitud. Sin ninguna palabra en común y con similitud
/// baja, el resultado es ajeno y se descarta; una coincidencia exacta nunca se descarta.
fn by_relevance(q: &str, hits: Vec<Hit>, sims: Option<Vec<Option<f32>>>) -> Vec<Hit> {
    if hits.is_empty() {
        return hits;
    }
    let terms = question_terms(q);
    let texts = hit_texts(&hits);
    let n = hits.len() as f32;
    let mut scored: Vec<(f32, Hit)> = hits
        .into_iter()
        .zip(&texts)
        .enumerate()
        .filter_map(|(i, (hit, text))| {
            let toks = fold_tokens(text);
            let shared = terms.iter().filter(|t| toks.contains(t)).count();
            let coverage = if terms.is_empty() {
                0.0
            } else {
                shared as f32 / terms.len() as f32
            };
            let sim = sims.as_ref().and_then(|s| s.get(i).copied().flatten());
            if shared == 0 && sim.is_some_and(|s| s < UNRELATED_SIMILARITY) {
                return None;
            }
            let position = 1.0 - i as f32 / n;
            let score = position * 0.4 + coverage * 0.3 + sim.unwrap_or(coverage) * 0.3;
            Some((score, hit))
        })
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    scored.into_iter().map(|(_, h)| h).collect()
}

/// `unicorn web "consulta"`: la respuesta (o el WSM) y, si `apis.toml` apagó algo, una línea
/// que lo dice para que la IA no lo dé por roto.
fn search(q: &str, cwd: &Path, config: &Config) -> Result<String> {
    let apis = Apis::load();
    let mut out = answer_or_wsm(q, cwd, config, &apis)?;
    if let Some(notice) = apis.notice() {
        out.push_str(&notice);
        out.push('\n');
    }
    Ok(out)
}

/// La cadena de API inteligentes (si hay alguna configurada) y el WSM, en paralelo. Con
/// respuesta: la respuesta y sus citas, y el anexo del WSM en modo API (sin repetir las citas);
/// sin respuesta, el WSM completo.
fn answer_or_wsm(q: &str, cwd: &Path, config: &Config, apis: &Apis) -> Result<String> {
    let limits = &config.web.limits;
    let store = store();
    let log = web_log_context(config);
    let chain = answers::configured(
        &Client::new(Arc::clone(&store)),
        default_store().as_ref(),
        apis,
    );
    let reads = limits.top.max(limits.answer_top) + SPARE_READS;
    let (answer, gathered) = std::thread::scope(|scope| {
        let asked = scope.spawn(|| {
            answers::first_answer_with_log(
                &chain,
                q,
                limits.answer_tokens,
                &Penalties::from(limits),
                &log,
            )
        });
        let gathered = gather(q, reads, config, apis, Arc::clone(&store), &log);
        (asked.join().ok().flatten(), gathered)
    });
    let Some(answer) = answer else {
        let found = assemble(
            q,
            gathered?,
            &[],
            limits.top,
            limits.suggestions,
            config.output.max_tokens,
        );
        note_web(found.raw_chars);
        return Ok(render_wsm(&found, cwd, config));
    };
    let cited: Vec<String> = answer.citations.iter().map(|(_, u)| u.clone()).collect();
    // el WSM puede fallar entero: la respuesta sola alcanza
    let found = gathered.ok().map(|g| {
        assemble(
            q,
            g,
            &cited,
            limits.answer_top,
            limits.answer_suggestions,
            limits.answer_content_tokens,
        )
    });
    let tally = strikes::record(cwd, Status::Ok, &config.strikes);
    let mut out = render_answer(&answer);
    // la respuesta de la API llega tal cual: su crudo es ella misma, más las páginas del anexo
    let pages = found.as_ref().map_or(0, |f| f.raw_chars);
    note_web(out.chars().count() + pages);
    if let Some(found) = found.filter(|f| f.results > 0) {
        out.push_str(&header(&format!(
            "more from the web ({} of {} results read, {})",
            found.read,
            found.results,
            found.used.join(", ")
        )));
        out.push_str(&found.top);
        out.push_str(&found.more);
        out.push_str(&footer(found.foot, limits.footer_tokens));
    }
    push_stop(&mut out, &tally);
    Ok(out)
}

/// La respuesta de una API con sus citas numeradas.
fn render_answer(answer: &answers::Answer) -> String {
    let mut out = header(&format!("answer ({})", answer.provider));
    out.push_str(&answer.text);
    out.push('\n');
    for (i, (title, url)) in answer.citations.iter().enumerate() {
        match title.is_empty() {
            true => out.push_str(&format!("[{}] {url}\n", i + 1)),
            false => out.push_str(&format!("[{}] {title} — {url}\n", i + 1)),
        }
    }
    out
}

/// Cabecera, extractos, sugerencias, pie y strikes de una búsqueda sin respuesta de API.
fn render_wsm(found: &Wsm, cwd: &Path, config: &Config) -> String {
    let used = found.used.join(", ");
    if found.results == 0 {
        let tally = strikes::record(cwd, Status::Empty, &config.strikes);
        let mut out = format!("-- no results ({used})\n");
        push_stop(&mut out, &tally);
        return out;
    }
    let status = if found.read == 0 || found.answered {
        Status::Ok
    } else {
        Status::Weak
    };
    let tally = strikes::record(cwd, status, &config.strikes);
    let mut out = if found.read > 0 {
        header(&format!(
            "high relevance ({} of {} results read, {used})",
            found.read, found.results
        ))
    } else {
        header(&format!("{} results ({used})", found.results))
    };
    out.push_str(&found.top);
    if !found.more.is_empty() {
        if found.read > 0 {
            out.push_str("-- low relevance:\n");
        }
        out.push_str(&found.more);
    }
    out.push_str(&footer(found.foot.clone(), config.web.limits.footer_tokens));
    push_stop(&mut out, &tally);
    out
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
    let name = Some(super::url_file_name(url))
        .filter(|n| !n.is_empty())
        .unwrap_or("download")
        .to_owned();
    let (program, args, target) = match tool {
        Tool::Curl => curl_download(argv, saves, name),
        _ => pwsh_download(tool, argv, url, name),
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
            human_size(meta.len()),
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

/// `curl` guardando en disco: siempre sigue redirecciones y falla con un código HTTP de error,
/// para que un 404 no quede guardado como si fuera el archivo.
fn curl_download(
    argv: &[String],
    saves: bool,
    name: String,
) -> (Option<PathBuf>, Vec<String>, String) {
    let program = exec::locate_any("curl");
    let mut args = argv.to_vec();
    let parsed = Tool::Curl.scan(argv);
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

/// `Invoke-WebRequest`/`iwr`: se rearma el comando con solo la URL y el destino.
fn pwsh_download(
    tool: Tool,
    argv: &[String],
    url: &str,
    name: String,
) -> (Option<PathBuf>, Vec<String>, String) {
    let parsed = tool.scan(argv);
    let target = args::values_ci(&parsed, &["-outfile"])
        .first()
        .map(|s| s.to_string())
        .unwrap_or(name);
    let command = format!(
        "Invoke-WebRequest -Uri {} -OutFile {} -UseBasicParsing",
        exec::ps_quote(url),
        exec::ps_quote(&target)
    );
    (exec::powershell(), exec::ps_args(command), target)
}

/// Tamaño legible para la confirmación de una descarga.
fn human_size(n: u64) -> String {
    const K: f64 = 1024.0;
    let f = n as f64;
    if f >= K * K * K {
        format!("{:.1} GB", f / (K * K * K))
    } else if f >= K * K {
        format!("{:.1} MB", f / (K * K))
    } else if f >= K {
        format!("{:.0} KB", f / K)
    } else {
        format!("{n} B")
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

    fn json_doc(content: String) -> Document {
        Document {
            url: "https://api.test/x.json".into(),
            content,
            json: true,
            ..Default::default()
        }
    }

    #[test]
    fn a_json_value_larger_than_the_budget_comes_cut_not_empty() {
        let value = "palabra ".repeat(300);
        // el lector ya entrega el JSON como `clave: valor` por línea
        let doc = json_doc(format!("clave: {value}\notra: x"));
        let picked = summarize(&doc, "clave", 100);
        let text = picked.text.join("");
        assert!(picked.answered);
        assert!(text.ends_with('…') && text.contains("palabra"), "{text}");
        assert!(estimate_tokens(&text) <= 100);
    }

    #[test]
    fn with_no_room_a_json_answer_is_not_answered() {
        let doc = json_doc("clave: valor".into());
        let picked = summarize(&doc, "clave", 0);
        assert!(!picked.answered);
    }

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

    #[test]
    fn the_clean_original_keeps_the_stop_line() {
        let mut page = doc("https://example.dev/a");
        page.content = "Short page.".into();
        let tally = strikes::Tally {
            status: Status::Weak,
            streak: 3,
            limit: 3,
        };
        let out = prefer_clean_original(&page, "x".repeat(200), &tally, 5000);
        assert!(out.starts_with("Short page.\nSTOP: "), "{out}");
    }

    #[test]
    fn a_short_page_is_delivered_whole_and_a_huge_page_respects_max_tokens() {
        let config = Config::default();
        // página corta: nunca más pesada que el original limpio
        let short_doc = crate::sources::html_document("https://example.dev/short", SAVED.into());
        let short_out = saved_page("https://example.dev/short", SAVED.into(), "", &config);
        assert!(
            short_out.contains("draft model to propose tokens"),
            "{short_out}"
        );
        assert!(
            short_out.chars().count() <= short_doc.content.chars().count() + 1,
            "{short_out}"
        );

        // página enorme sin pregunta: el techo indicativo max_tokens (5000) permite mucho más
        // que el viejo límite fijo de 700
        let words = [
            "scheduler",
            "worker",
            "reactor",
            "timer",
            "channel",
            "mutex",
            "semaphore",
            "spawn",
            "blocking",
            "budget",
            "waker",
            "poll",
            "socket",
            "signal",
            "process",
            "metrics",
        ];
        let html: String = (0..1500)
            .map(|i| {
                let (a, b, c) = (words[i % 16], words[(i / 16) % 16], words[(i / 256) % 16]);
                format!(
                    "<h2>Section {i}</h2><p>In the tokio runtime the {a} talks to the {b} \
                     through the {c}, and case {i} shows how {b} and {a} share the {c}.</p>"
                )
            })
            .collect();
        let html = format!("<html><body><h1>Tokio</h1>{html}</body></html>");
        let page = crate::sources::html_document("https://example.dev/tokio", html);
        let size = |tokens: usize| -> usize {
            summarize(&page, "", tokens)
                .text
                .iter()
                .map(|t| t.chars().count())
                .sum()
        };
        let (small_cap, default_cap) = (size(700), size(config.output.max_tokens));
        assert!(default_cap > small_cap * 3, "{small_cap} {default_cap}");
    }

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
            anchors: e.anchors,
        }
    }

    #[test]
    fn a_saved_page_answers_within_limits_and_reports_what_it_left() {
        let d = doc("https://site.dev/spec");
        let q = "draft model verifies tokens";
        // presupuesto chico: entra el párrafo que responde, no la historia ni la tabla
        let mut picked = summarize(&d, q, 50);
        let text = std::mem::take(&mut picked.text);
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

    fn hit(n: usize, title: &str) -> Hit {
        Hit {
            title: title.to_owned(),
            url: format!("https://site{n}.dev/page"),
            line: format!("about {title}"),
        }
    }

    fn page_doc(url: &str) -> Document {
        Document {
            url: url.to_owned(),
            title: None,
            // cada página dice algo distinto: un párrafo repetido no se muestra dos veces
            content: format!("Speculative decoding uses a draft model to propose tokens ({url})."),
            warnings: vec![],
            images: 0,
            links: vec![],
            json: false,
            anchors: vec![],
        }
    }

    /// 12 resultados útiles, todos legibles.
    fn twelve() -> (Vec<Hit>, Vec<Document>) {
        let hits: Vec<Hit> = (0..12).map(|n| hit(n, "speculative decoding")).collect();
        let docs = hits.iter().map(|h| page_doc(&h.url)).collect();
        (hits, docs)
    }

    /// Página con las anclas de los RFC: el `id` del título y el de su `section`.
    const SECTIONS: &str = r#"<html><head><title>HTTP Semantics</title></head><body><main>
<section id="section-1"><h2 id="name-introduction">Introduction</h2>
<p>The Hypertext Transfer Protocol is a stateless application-level protocol for distributed hypertext information systems and this paragraph only introduces it.</p></section>
<section id="section-2"><h2 id="name-retry-after">Retry-After</h2>
<p>The Retry-After field value can be either an HTTP-date or a number of seconds to delay after receiving the response.</p></section>
</main></body></html>"#;

    #[test]
    fn the_id_of_a_section_container_reads_that_section() {
        let config = Config::default();
        let url = "https://rfc.test/rfc.html#section-2";
        let out = saved_page(url, SECTIONS.into(), "", &config);
        assert!(out.contains("a number of seconds"), "{out}");
        assert!(!out.contains("stateless"), "{out}");
    }

    #[test]
    fn a_missing_anchor_says_so_and_lists_the_sections() {
        let config = Config::default();
        let url = "https://rfc.test/rfc.html#section-9";
        let out = saved_page(url, SECTIONS.into(), "", &config);
        assert!(
            out.contains("NOTE: #section-9 is not on this page"),
            "{out}"
        );
        assert!(out.contains("-- other sections:"), "{out}");
        assert!(out.contains("Retry-After (#name-retry-after)"), "{out}");
        // no se hace pasar el comienzo de la página por la sección pedida
        assert!(!out.contains("stateless"), "{out}");
        assert!(!out.contains("no readable text"), "{out}");
        // con pregunta, responde sobre la página entera y avisa igual
        let asked = saved_page(url, SECTIONS.into(), "Retry-After seconds", &config);
        assert!(asked.contains("a number of seconds"), "{asked}");
        assert!(
            asked.contains("NOTE: #section-9 is not on this page"),
            "{asked}"
        );
    }

    #[test]
    fn a_paragraph_already_shown_is_not_repeated_in_the_next_result() {
        let hits: Vec<Hit> = (0..2).map(|n| hit(n, "speculative decoding")).collect();
        let mut docs: Vec<Document> = hits.iter().map(|h| page_doc(&h.url)).collect();
        let shared = "Speculative decoding verifies draft tokens in one pass of the large model.";
        for d in &mut docs {
            d.content = format!("{}\n\n{shared}", d.content);
        }
        let read: Vec<(String, Document)> = hits.iter().map(|h| h.url.clone()).zip(docs).collect();
        let out = compose("speculative decoding", &hits, &read, 2, 0, 600);
        assert_eq!(out.read, 2);
        assert_eq!(out.top.matches(shared).count(), 1, "{}", out.top);
    }

    #[test]
    fn without_api_three_extracts_and_five_suggestions() {
        let (hits, docs) = twelve();
        let read: Vec<(String, Document)> = hits
            .iter()
            .zip(docs)
            .map(|(h, d)| (h.url.clone(), d))
            .collect();
        let out = compose("speculative decoding", &hits, &read, 3, 5, 600);
        assert_eq!(out.read, 3);
        assert_eq!(out.top.matches("\n[").count() + 1, 3, "{}", out.top);
        // el crudo son las tres páginas con extracto, enteras (no las sugerencias)
        let pages: usize = read[..3]
            .iter()
            .map(|(_, d)| d.content.chars().count())
            .sum();
        assert_eq!(out.raw_chars, pages);
        assert_eq!(out.more.lines().count(), 5);
        // lo leído no se repite entre las sugerencias
        assert!(!out.more.contains("site0.dev") && out.more.contains("site3.dev"));
        let api = compose("speculative decoding", &hits, &read, 1, 4, 300);
        assert_eq!((api.read, api.more.lines().count()), (1, 4));
        assert!(api.more.contains("site1.dev"));
    }

    #[test]
    fn a_page_that_cannot_be_read_gives_its_place_to_the_next() {
        let (hits, docs) = twelve();
        // la 1.ª no se pudo leer
        let read: Vec<(String, Document)> = hits
            .iter()
            .zip(docs)
            .skip(1)
            .map(|(h, d)| (h.url.clone(), d))
            .collect();
        let out = compose("speculative decoding", &hits, &read, 3, 5, 600);
        assert!(
            out.top
                .starts_with("[1] speculative decoding — https://site1.dev/page")
        );
        // la que no se leyó queda como sugerencia
        assert!(
            out.more
                .starts_with("- speculative decoding — https://site0.dev/page")
        );
        // con menos resultados, menos
        let few = compose("speculative decoding", &hits[..2], &read, 3, 5, 600);
        assert_eq!((few.read, few.more.lines().count()), (1, 1));
    }

    #[test]
    fn urls_cited_by_the_api_are_not_repeated() {
        let hits = vec![hit(1, "a"), hit(2, "b")];
        let left = without(hits, &["HTTPS://SITE1.dev/page/".to_owned()]);
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].url, "https://site2.dev/page");
    }

    #[test]
    fn unrelated_results_are_dropped_and_exact_matches_kept() {
        let hits = vec![
            hit(1, "cooking pasta at home"),
            hit(2, "llama.cpp b4521 release notes"),
            hit(3, "gardening tips"),
        ];
        // Blink: la receta y la jardinería no se parecen a la pregunta; la 2.ª, poco, pero
        // nombra la versión exacta
        let sims = Some(vec![Some(0.05), Some(0.1), Some(0.6)]);
        let ranked = by_relevance("llama.cpp b4521", hits, sims);
        let titles: Vec<&str> = ranked.iter().map(|h| h.title.as_str()).collect();
        assert_eq!(titles, ["llama.cpp b4521 release notes", "gardening tips"]);
        // sin modelo no se descarta nada: solo se ordena
        let hits = vec![hit(1, "cooking pasta"), hit(2, "llama.cpp b4521")];
        let ranked = by_relevance("llama.cpp b4521", hits, None);
        assert_eq!(ranked.len(), 2);
        assert_eq!(ranked[0].title, "llama.cpp b4521");
    }

    #[test]
    fn download_sizes() {
        assert_eq!(human_size(12), "12 B");
        assert_eq!(human_size(545 * 1024), "545 KB");
    }
}
