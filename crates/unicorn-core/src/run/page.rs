//! Salida por etapas, con un mensaje corto al inicio de cada una:
//! `-- high relevance` (lo mejor con contenido, hasta `content_tokens`), `-- low relevance` (el
//! resto en el formato de la herramienta, hasta `total_tokens`), y al final lo omitido, lo que
//! quedó afuera por tope y, si corresponde, `TRY`/`STOP`.
use std::collections::BTreeSet;

use super::analyze::{Intent, RankedLines, Unit, excerpt};
use super::found::{Content, Hit, Output};
use super::strikes::{Status, Tally};
use crate::config::Output as Limits;
use crate::model::Ranked;
use crate::tokens::{chars_for, clip};

/// Caracteres de una línea mostrada.
const LINE_CHARS: usize = 200;
/// Tokens reservados para el pie (avisos, omitidos, `-- N more`, `TRY`/`STOP`).
const FOOTER_TOKENS: usize = 70;

/// Página en construcción con su presupuesto.
struct Page {
    body: String,
    /// Caracteres de `body`: se suman al escribir, así `fits` no recuenta todo el cuerpo.
    body_chars: usize,
    foot: Vec<String>,
    total_chars: usize,
}

impl Page {
    fn new(limits: &Limits) -> Self {
        Page {
            body: String::new(),
            body_chars: 0,
            foot: vec![],
            total_chars: chars_for(limits.total_tokens.saturating_sub(FOOTER_TOKENS)),
        }
    }

    fn fits(&self, extra: &str) -> bool {
        self.body_chars + extra.chars().count() <= self.total_chars
    }

    fn set_body(&mut self, body: String) {
        self.body_chars = body.chars().count();
        self.body = body;
    }

    fn push(&mut self, text: &str) {
        self.body_chars += text.chars().count();
        self.body.push_str(text);
    }

    fn finish(self) -> String {
        let mut s = self.body;
        for f in self.foot {
            s.push_str(&f);
            s.push('\n');
        }
        s
    }
}

/// `1 file` / `3 files`.
pub(super) fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// Con qué se buscó la relación, para el mensaje de omitidos.
fn ranking_flags(intent: &Intent) -> &'static str {
    match (
        intent.words.is_empty(),
        intent.zones.is_empty() && intent.weight_words.is_empty(),
    ) {
        (false, true) => "--words",
        (true, false) => "--weight",
        _ => "--words/--weight",
    }
}

/// `-- omitted N files with no relation to --words`.
pub fn omitted_line(n: usize, noun: (&str, &str), intent: &Intent) -> Option<String> {
    (n > 0).then(|| {
        format!(
            "-- omitted {} with no relation to {}",
            plural(n, noun.0, noun.1),
            ranking_flags(intent)
        )
    })
}

/// Pie común: avisos de la herramienta, corte de la salida, strikes.
fn common_foot(
    page: &mut Page,
    out: &Output,
    max_lines: usize,
    tally: &Tally,
    try_names: &[String],
) {
    for n in &out.notes {
        page.foot.push(clip(n, LINE_CHARS));
    }
    if out.cut {
        page.foot.push(format!(
            "-- output cut at {max_lines} lines or the time limit; narrow with -g or a path"
        ));
    }
    strikes_foot(&mut page.foot, tally, try_names);
}

/// `TRY:` en una búsqueda débil y `STOP:` cuando se llegó al tope de strikes.
pub fn strikes_foot(foot: &mut Vec<String>, tally: &Tally, try_names: &[String]) {
    match tally.status {
        Status::Weak if !try_names.is_empty() => foot.push(format!(
            "TRY: {} (real names from the results)",
            try_names.join(", ")
        )),
        Status::Weak => foot.push("TRY: other words, or the names the code uses".into()),
        _ => {}
    }
    foot.extend(stop_line(tally));
}

/// `STOP:` cuando se llegó al tope de strikes (2 vacíos o 3 débiles seguidos).
pub fn stop_line(tally: &Tally) -> Option<String> {
    tally.stop().then(|| {
        format!(
            "STOP: no useful results in {} searches; answer with what you have or change the approach",
            tally.streak
        )
    })
}

/// Sin resultados: una línea, y el pie de strikes.
pub fn no_results(out: &Output, tally: &Tally) -> String {
    let mut s = format!("-- no results ({})\n", out.engine);
    let mut foot = vec![];
    for n in &out.notes {
        foot.push(clip(n, LINE_CHARS));
    }
    strikes_foot(&mut foot, tally, &[]);
    for f in foot {
        s.push_str(&f);
        s.push('\n');
    }
    s
}

/// Error de la herramienta: su mensaje tal cual. No es strike.
pub fn error(out: &Output, message: &str) -> String {
    let mut s = format!("-- error ({}):\n", out.engine);
    for l in message.lines().take(10) {
        s.push_str(&clip(l, LINE_CHARS));
        s.push('\n');
    }
    for n in &out.notes {
        s.push_str(n);
        s.push('\n');
    }
    s
}

/// Salida de una herramienta que no se rankea (escrituras, envíos): stdout y stderr tal cual,
/// con el tope total, y el código de salida si falló.
pub fn direct(name: &str, ran: &super::exec::Ran, limits: &Limits) -> String {
    let budget = chars_for(limits.total_tokens.saturating_sub(FOOTER_TOKENS));
    let mut s = format!("-- {name} ran as-is:\n");
    let mut shown = 0;
    let mut used = s.chars().count();
    let stderr: Vec<&str> = ran.stderr.lines().collect();
    for l in ran
        .lines
        .iter()
        .map(String::as_str)
        .chain(stderr.iter().copied())
    {
        if used + l.chars().count() + 1 > budget {
            break;
        }
        let line = clip(l, LINE_CHARS);
        used += line.chars().count() + 1;
        s.push_str(&line);
        s.push('\n');
        shown += 1;
    }
    let total = ran.lines.len() + stderr.len();
    if shown < total || ran.cut {
        s.push_str(&format!(
            "-- cut: {} more lines\n",
            total.saturating_sub(shown)
        ));
    }
    if ran.timed_out {
        s.push_str("-- stopped at the time limit\n");
    }
    match ran.code {
        Some(0) if total == 0 => s.push_str("-- done, no output\n"),
        Some(0) | None => {}
        Some(code) => s.push_str(&format!("-- exit code {code}\n")),
    }
    s
}

/// Lo que va debajo de la etapa alta: las líneas del anexo (`-- related:`, `-- often used
/// with:`) y las rutas que sugiere la memoria de archivos.
#[derive(Debug, Default)]
pub struct Annex {
    pub lines: Vec<String>,
    pub suggested: Vec<String>,
}

/// La página de coincidencias y lo que se anota de ella. `suggested` solo trae lo sugerido si
/// el anexo entró en la página: lo que no se vio no cuenta como dado.
#[derive(Debug, Default)]
pub struct LinesPage {
    pub text: String,
    /// Archivos a la vista en las dos etapas.
    pub shown: Vec<String>,
    /// Archivos de la etapa alta (vacío si no hubo etapa alta).
    pub top: Vec<String>,
    pub suggested: Vec<String>,
}

/// `rg`/`grep`/`Select-String`.
#[allow(clippy::too_many_arguments)]
pub fn lines(
    out: &Output,
    hits: &[Hit],
    ranked: &RankedLines,
    intent: &Intent,
    limits: &Limits,
    max_lines: usize,
    tally: &Tally,
    try_names: &[String],
    related: impl FnOnce(&[Unit]) -> Annex,
) -> LinesPage {
    let matches = hits.iter().filter(|h| !h.context).count();
    if matches == 0 {
        return LinesPage {
            text: no_results(out, tally),
            ..LinesPage::default()
        };
    }
    let files: BTreeSet<&str> = hits.iter().map(|h| h.path.as_str()).collect();
    let mut page = Page::new(limits);
    let content_chars = chars_for(limits.content_tokens);
    let head = |count| {
        format!(
            "-- high relevance ({count} of {} in {}):\n",
            plural(matches, "match", "matches"),
            plural(files.len(), "file", "files")
        )
    };
    let room = content_chars.min(
        page.total_chars
            .saturating_sub(head(matches).chars().count()),
    );
    let (high, shown, visible) =
        high_relevance(&ranked.units, hits, intent, limits.max_candidates, room);
    let level1 = visible.len();
    let top: Vec<String> = visible.iter().map(|u| u.path.clone()).collect();
    let mut suggested = vec![];
    if level1 > 0 {
        let in_high = shown.iter().filter(|&&i| !hits[i].context).count();
        page.set_body(head(in_high) + &high);
        let annex = related(&visible);
        let text: String = annex.lines.iter().map(|line| format!("{line}\n")).collect();
        if !text.is_empty() && page.fits(&text) {
            page.push(&text);
            suggested = annex.suggested;
        }
    }
    // etapa baja: el resto de las coincidencias, en el formato de la herramienta
    let rest: Vec<usize> = ranked
        .units
        .iter()
        .flat_map(|u| u.hits.iter().copied())
        .filter(|&i| !hits[i].context && !shown.contains(&i))
        .collect();
    let mut listed = 0;
    if !rest.is_empty() {
        let head = if level1 > 0 {
            "-- low relevance:\n".to_owned()
        } else {
            format!(
                "-- {} in {}:\n",
                plural(matches, "match", "matches"),
                plural(files.len(), "file", "files")
            )
        };
        if page.fits(&head) {
            page.push(&head);
            for &i in &rest {
                let h = &hits[i];
                let line = format!("{}:{}:{}\n", h.path, h.line, clip(h.text.trim_end(), 160));
                if !page.fits(&line) {
                    break;
                }
                page.push(&line);
                listed += 1;
            }
        }
    }
    let shown_files: BTreeSet<&str> = shown
        .iter()
        .chain(&rest[..listed])
        .filter(|&&i| !hits[i].context)
        .map(|&i| hits[i].path.as_str())
        .collect();
    crate::stats::note_page(shown_files.len(), level1);
    if let Some(line) = omitted_line(ranked.omitted_files, ("file", "files"), intent) {
        page.foot.push(line);
    }
    let left: Vec<usize> = rest[listed..].to_vec();
    if !left.is_empty() {
        let files: BTreeSet<&str> = left.iter().map(|&i| hits[i].path.as_str()).collect();
        page.foot.push(format!(
            "-- {} more {} in {} (narrow with -g, a path or --words)",
            left.len(),
            if left.len() == 1 { "match" } else { "matches" },
            plural(files.len(), "file", "files")
        ));
    }
    let shown: Vec<String> = shown_files.into_iter().map(str::to_owned).collect();
    common_foot(&mut page, out, max_lines, tally, try_names);
    LinesPage {
        text: page.finish(),
        shown,
        top,
        suggested,
    }
}

/// Etapa alta: los bloques de mayor puntaje que entran en `room`. Devuelve el texto, los
/// índices de `hits` que quedaron a la vista y las unidades mostradas (con su cuerpo visible).
fn high_relevance(
    units: &[Unit],
    hits: &[Hit],
    intent: &Intent,
    max_candidates: usize,
    room: usize,
) -> (String, BTreeSet<usize>, Vec<Unit>) {
    let mut high = String::new();
    let mut shown: BTreeSet<usize> = BTreeSet::new();
    let mut visible = Vec::new();
    for unit in units {
        if visible.len() >= max_candidates {
            break;
        }
        let symbol = unit
            .symbol
            .as_ref()
            .map_or(String::new(), |s| format!(" {s}"));
        let title = format!(
            "[{}] {}:{}-{}{symbol}\n",
            visible.len() + 1,
            unit.path,
            unit.lines[0],
            unit.lines[1]
        );
        let matched: BTreeSet<_> = unit
            .hits
            .iter()
            .filter(|&&i| !hits[i].context)
            .map(|&i| hits[i].line)
            .collect();
        let mut block = title.clone();
        let mut body = Vec::new();
        for row in excerpt(unit, hits) {
            if let Some((n, text)) = row {
                let sep = if matched.contains(&n) { ':' } else { '-' };
                let text = clip(&text, LINE_CHARS);
                block.push_str(&format!("{n}{sep}{text}\n"));
                body.push((n, text));
            } else {
                block.push_str("…\n");
            }
        }
        let left = room.saturating_sub(high.chars().count());
        if block.chars().count() > left {
            // no entra entero: las coincidencias reales que quepan, primero una definición exacta
            // y después las de mayor cobertura; el puntaje del bloque no cambia
            let mut rows: Vec<_> = unit
                .hits
                .iter()
                .map(|&i| &hits[i])
                .filter(|h| !h.context)
                .map(|h| {
                    let key = (
                        intent.exact_definition(&h.text),
                        intent.coverage("", &h.text),
                    );
                    (key, (h.line, ':', clip(&h.text, LINE_CHARS)))
                })
                .collect();
            rows.sort_by(|(a, ra), (b, rb)| {
                b.0.cmp(&a.0)
                    .then(b.1.total_cmp(&a.1))
                    .then(ra.0.cmp(&rb.0))
            });
            let Some((short, kept)) =
                abbreviated(&title, rows.into_iter().map(|(_, r)| r).collect(), left)
            else {
                continue;
            };
            block = short;
            body = kept.into_iter().map(|(n, _, text)| (n, text)).collect();
        }
        let numbers: BTreeSet<_> = body.iter().map(|(n, _)| *n).collect();
        let visible_hits: Vec<_> = unit
            .hits
            .iter()
            .copied()
            .filter(|&i| numbers.contains(&hits[i].line))
            .collect();
        shown.extend(&visible_hits);
        high.push_str(&block);
        visible.push(Unit {
            body: Some(body),
            hits: visible_hits,
            ..unit.clone()
        });
    }
    (high, shown, visible)
}

/// `find`, `ls`, `Get-ChildItem`, `rg -l`, `-c`: una línea por elemento en el orden dado, con
/// `head` como mensaje de la etapa.
pub fn paths(
    out: &Output,
    head: &str,
    items: &[String],
    omitted: Option<String>,
    limits: &Limits,
    max_lines: usize,
    tally: &Tally,
) -> (String, usize) {
    if items.is_empty() && omitted.is_none() {
        return (no_results(out, tally), 0);
    }
    let mut page = Page::new(limits);
    page.set_body(format!("{head}\n"));
    let mut listed = 0;
    for item in items {
        let line = format!("{}\n", clip(item, LINE_CHARS));
        if !page.fits(&line) {
            break;
        }
        page.push(&line);
        listed += 1;
    }
    crate::stats::note_page(listed, 0);
    if let Some(line) = omitted {
        page.foot.push(line);
    }
    if listed < items.len() {
        page.foot.push(format!(
            "-- {} more (narrow with a path, a pattern or --words)",
            items.len() - listed
        ));
    }
    common_foot(&mut page, out, max_lines, tally, &[]);
    (page.finish(), listed)
}

/// `40 s ago` / `2 min ago`.
pub(super) fn ago(secs: u64) -> String {
    if secs < 60 {
        format!("{secs} s ago")
    } else {
        format!("{} min ago", secs / 60)
    }
}

/// La línea de la memoria corta ([`crate::memory::recent`]): qué se le había dado ya a este
/// agente y hace cuánto. Con `nothing_new`, avisa que no hay otros resultados.
pub fn already_shown(paths: &[&str], age_secs: u64, nothing_new: bool) -> String {
    // pocos nombres: la línea orienta, la lista completa ya la tuvo el agente
    const NAMES: usize = 3;
    let ago = ago(age_secs);
    if nothing_new {
        return format!(
            "-- no other results than those shown {ago}; change the pattern, the folder or --words
"
        );
    }
    let mut names = paths
        .iter()
        .take(NAMES)
        .copied()
        .collect::<Vec<_>>()
        .join(", ");
    if paths.len() > NAMES {
        names.push_str(&format!(" (+{})", paths.len() - NAMES));
    }
    format!(
        "-- {} already shown {ago}, now last: {names}
",
        plural(paths.len(), "file", "files")
    )
}

/// `cat`/`head`/`tail`/`sed -n`/`Get-Content` sin `--words`: el contenido tal cual, con tope.
pub fn content_plain(out: &Output, c: &Content, limits: &Limits) -> String {
    let budget = chars_for(limits.total_tokens.saturating_sub(FOOTER_TOKENS));
    let mut s = String::new();
    let mut shown = 0;
    let mut used = 0;
    for l in &c.lines {
        let len = l.chars().count();
        if used + len + 1 > budget {
            break;
        }
        used += len + 1;
        s.push_str(l);
        s.push('\n');
        shown += 1;
    }
    if shown < c.lines.len() {
        let next = c.first_line as usize + shown;
        let end = c
            .total_lines
            .map_or(next + 150, |t| (t as usize).min(next + 150));
        match &c.path {
            Some(p) => s.push_str(&format!(
                "-- cut at line {next}{}; use sed -n '{next},{end}p' {p} (or --words to get only what answers)\n",
                c.total_lines.map_or(String::new(), |t| format!(" of {t}"))
            )),
            None => s.push_str(&format!("-- cut after {shown} lines\n")),
        }
    }
    for n in &out.notes {
        s.push_str(n);
        s.push('\n');
    }
    s
}

/// Una fila de un bloque: línea, separador (`:` coincidencia, `-` contexto) y texto.
type Row = (u32, char, String);

/// Un bloque que no entra entero: de `rows` (de mayor a menor prioridad) las que caben junto a
/// `title`, en orden de línea y con `…` en los huecos. Sin ninguna que quepa, `None`: queda la
/// ubicación para la etapa baja.
fn abbreviated(title: &str, rows: Vec<Row>, left: usize) -> Option<(String, Vec<Row>)> {
    let mut kept: Vec<Row> = vec![];
    for row in rows {
        let at = kept.partition_point(|r| r.0 < row.0);
        kept.insert(at, row);
        if render_rows(title, &kept).chars().count() > left {
            kept.remove(at);
        }
    }
    (!kept.is_empty()).then(|| (render_rows(title, &kept), kept))
}

fn render_rows(title: &str, rows: &[Row]) -> String {
    let mut out = title.to_owned();
    let mut last = None;
    for (n, sep, text) in rows {
        if last.is_some_and(|l: u32| l + 1 < *n) {
            out.push_str("…\n");
        }
        out.push_str(&format!("{n}{sep}{text}\n"));
        last = Some(*n);
    }
    out
}

/// Lectura con `--words`: las partes que responden (etapa alta) y las otras secciones como
/// `ARCHIVO:A-B` (etapa baja). `omitted` = partes sin relación que no se listan.
pub fn content_words(
    out: &Output,
    c: &Content,
    parts: &[Ranked],
    omitted: usize,
    intent: &Intent,
    limits: &Limits,
    tally: &Tally,
) -> String {
    let path = c.path.as_deref().unwrap_or("-");
    let mut page = Page::new(limits);
    let content_chars = chars_for(limits.content_tokens);
    let from = c.first_line;
    let to = from + c.lines.len().saturating_sub(1) as u32;
    let header = |count| {
        format!(
            "-- high relevance ({} of {path}):\n",
            plural(count, "part", "parts")
        )
    };
    let room = content_chars.min(
        page.total_chars
            .saturating_sub(header(parts.len()).chars().count()),
    );
    let mut high = String::new();
    let mut level1 = 0;
    let mut rest = vec![];
    for r in parts {
        let cand = &r.candidate;
        let [a, b] = cand.origin.lines().unwrap_or([from, to]);
        let (a, b) = (a.max(from), b.min(to));
        let symbol = cand
            .symbol
            .as_deref()
            .map_or(String::new(), |s| format!(" {s}"));
        let title = format!("[{}] {path}:{a}-{b}{symbol}\n", level1 + 1);
        let left = room.saturating_sub(high.chars().count());
        let mut block = title.clone();
        let mut rows = Vec::new();
        for n in a..=b {
            let text = &c.lines[(n - from) as usize];
            let coverage = intent.coverage("", text);
            let sep = if !intent.words.is_empty() && coverage > 0.0 {
                ':'
            } else {
                '-'
            };
            let text = clip(text, LINE_CHARS);
            block.push_str(&format!("{n}{sep}{text}\n"));
            rows.push((coverage, (n, sep, text)));
        }
        if block.chars().count() > left {
            // no entra entero: las líneas con las palabras, de mayor cobertura a menor, y la
            // primera (la firma) para orientar; sin palabras en el rango, solo la firma
            let first = rows.first().map(|(_, r)| r.clone());
            let mut hit: Vec<_> = rows.into_iter().filter(|(_, r)| r.1 == ':').collect();
            hit.sort_by(|(a, ra), (b, rb)| b.total_cmp(a).then(ra.0.cmp(&rb.0)));
            let mut ordered: Vec<_> = hit.into_iter().map(|(_, r)| r).collect();
            if let Some(first) = first.filter(|f| !ordered.iter().any(|r| r.0 == f.0)) {
                ordered.push(first);
            }
            if let Some((short, _)) = abbreviated(&title, ordered, left) {
                block = short;
            }
        }
        if level1 < limits.max_candidates && block.chars().count() <= left {
            high.push_str(&block);
            level1 += 1;
        } else {
            rest.push(format!("{path}:{a}-{b}{symbol}"));
        }
    }
    if level1 > 0 {
        page.set_body(format!(
            "-- high relevance ({} of {path}):\n{high}",
            plural(level1, "part", "parts")
        ));
    }
    crate::stats::note_page(1, level1);
    if !rest.is_empty() {
        page.push("-- low relevance:\n");
        let mut listed = 0;
        for r in &rest {
            let line = format!("{r}\n");
            if !page.fits(&line) {
                break;
            }
            page.push(&line);
            listed += 1;
        }
        if listed < rest.len() {
            page.foot
                .push(format!("-- {} more parts", rest.len() - listed));
        }
    }
    if let Some(line) = omitted_line(omitted, ("part", "parts"), intent) {
        page.foot.insert(0, line);
    }
    common_foot(&mut page, out, 0, tally, &[]);
    page.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::found::Found;
    use crate::run::strikes::Status;

    /// Una página de una coincidencia con un anexo de `annex_line` que sugiere `b.rs`.
    fn page_with_annex(annex_line: &str) -> LinesPage {
        let hits = vec![Hit {
            path: "a.rs".into(),
            line: 3,
            text: "fn decode() {}".into(),
            context: false,
        }];
        let ranked = RankedLines {
            units: vec![Unit {
                path: "a.rs".into(),
                lines: [3, 3],
                symbol: None,
                score: 1.0,
                hits: vec![0],
                body: None,
                coverage: 1.0,
                related: true,
            }],
            ranked: vec![],
            omitted_files: 0,
            nothing_related: false,
        };
        let out = Output::new(Found::Lines(hits.clone()), "rg");
        let intent = Intent::new(&["decode".into()], &[], &[]);
        let tally = Tally {
            status: Status::Ok,
            streak: 0,
            limit: u32::MAX,
        };
        lines(
            &out,
            &hits,
            &ranked,
            &intent,
            &Limits::default(),
            100,
            &tally,
            &[],
            |_| Annex {
                lines: vec![annex_line.to_owned()],
                suggested: vec!["b.rs".into()],
            },
        )
    }

    #[test]
    fn what_was_suggested_counts_only_if_the_annex_fits() {
        let fits = page_with_annex("-- often used with: b.rs");
        assert!(
            fits.text.contains("-- often used with: b.rs"),
            "{}",
            fits.text
        );
        assert_eq!(fits.suggested, ["b.rs"]);
        assert_eq!(fits.top, ["a.rs"]);
        // un anexo que no entra no se muestra ni cuenta como sugerido; la etapa alta sí
        let huge = format!("-- often used with: {}", "x".repeat(20_000));
        let cut = page_with_annex(&huge);
        assert!(!cut.text.contains("often used with"), "{}", cut.text);
        assert!(cut.suggested.is_empty());
        assert_eq!(cut.top, ["a.rs"]);
    }
}
