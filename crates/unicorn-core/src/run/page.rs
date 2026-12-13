//! Salida adaptativa por etapas, con un mensaje corto al inicio de cada una:
//! `-- high relevance` (lo mejor con contenido), `-- low relevance` (el resto en el formato de
//! la herramienta), y al final lo omitido, lo que quedó afuera por tope y, si corresponde,
//! `TRY`/`STOP`.
//!
//! Toda decisión de tamaño pasa por [`crate::budget`]: techos proporcionales para búsquedas y
//! listados filtrados, techo indicativo [`take_lines`] para documentos y volcados sin filtro,
//! y la invariante universal [`keep_if_smaller`] («nunca más pesado que el original»).
use std::collections::BTreeSet;
use std::path::Path;

use super::analyze::{Intent, RankedLines, Unit, excerpt};
use super::found::{Content, Hit, Output};
use super::group_paths;
use super::plural;
use super::strikes::{Status, Tally};
use crate::budget::{KNEE, Proportional, SearchBudgets, below_knee, keep_if_smaller, take_lines};
use crate::config::Output as Limits;
use crate::model::Ranked;
use crate::tokens::{chars_for, clip, tokens_for};

/// Caracteres de una línea mostrada.
const LINE_CHARS: usize = 200;
/// Tokens reservados para el pie (avisos, omitidos, `-- N more`, `TRY`/`STOP`).
const FOOTER_TOKENS: usize = 70;
/// Freno de relevancia en etapa baja: por debajo de esta fracción del mejor puntaje (si la unidad
/// además no está relacionada) se omite de `-- low relevance:`.
const LOW_KNEE: f32 = 0.15;
/// Tope compacto de refuerzos (`-- low relevance:`) en lectura de documentos con `--words`.
const DOC_REINFORCEMENT_TOKENS: usize = 160;

/// Página en construcción con su presupuesto de cuerpo.
struct Page {
    body: String,
    /// Caracteres de `body`: se suman al escribir, así `fits` no recuenta todo el cuerpo.
    body_chars: usize,
    foot: Vec<String>,
    total_chars: usize,
}

impl Page {
    fn with_budget(total_tokens: usize) -> Self {
        let body_tokens = if total_tokens > FOOTER_TOKENS {
            total_tokens - FOOTER_TOKENS
        } else {
            total_tokens
        };
        Page {
            body: String::new(),
            body_chars: 0,
            foot: vec![],
            total_chars: chars_for(body_tokens),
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

    /// Suma el anexo si tiene algo y entra; lo que no se vio no cuenta como sugerido.
    fn push_annex(&mut self, annex: &Annex) -> bool {
        let text: String = annex.lines.iter().map(|line| format!("{line}\n")).collect();
        let shown = !text.is_empty() && self.fits(&text);
        if shown {
            self.push(&text);
        }
        shown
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
/// con el techo indicativo `max_tokens`, y el código de salida si falló.
pub fn direct(name: &str, ran: &super::exec::Ran, limits: &Limits) -> String {
    let ceiling = limits.max_tokens.saturating_sub(FOOTER_TOKENS).max(1);
    let stderr: Vec<&str> = ran.stderr.lines().collect();
    let lines = ran.lines.iter().map(String::as_str);
    let taken = take_lines(
        lines
            .chain(stderr.iter().copied())
            .map(|l| clip(l, LINE_CHARS)),
        ceiling,
    );
    let mut s = format!("-- {name} ran as-is:\n{}", taken.text);
    let shown = taken.lines;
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

/// Quién arma la página y, con eso, cómo se acota.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Policy {
    /// Respuesta de Unicorn: techos según el tamaño original y, sin señal de relevancia, solo
    /// reordenar. Los extractos nunca pesan más que la salida de la herramienta.
    Answer,
    /// `post-tool`: achicar al techo que ya calculó quien llama, que compara contra stdout.
    Reduce(usize),
}

/// Lo que comparten las páginas de resultados.
pub struct Request<'a> {
    pub out: &'a Output,
    pub intent: &'a Intent,
    pub limits: &'a Limits,
    pub max_lines: usize,
    pub tally: &'a Tally,
    pub policy: Policy,
}

/// Las coincidencias de una búsqueda y cómo quedaron ordenadas.
struct Matches<'a> {
    hits: &'a [Hit],
    ranked: &'a RankedLines,
    try_names: &'a [String],
}

impl Matches<'_> {
    /// Las coincidencias reales (sin contexto), de la más a la menos relacionada.
    fn in_order(&self) -> impl Iterator<Item = usize> {
        self.ranked
            .units
            .iter()
            .flat_map(|u| u.hits.iter().copied())
            .filter(|&i| !self.hits[i].context)
    }

    fn count(&self) -> usize {
        self.hits.iter().filter(|h| !h.context).count()
    }

    /// `N matches in F files`.
    fn totals(&self) -> String {
        let files: BTreeSet<&str> = self.hits.iter().map(|h| h.path.as_str()).collect();
        format!(
            "{} in {}",
            plural(self.count(), "match", "matches"),
            plural(files.len(), "file", "files")
        )
    }
}

/// `rg`/`grep`/`Select-String`: dos etapas (los mejores con su código y el resto como líneas),
/// o solo las líneas reordenadas cuando no hay con qué medir la relevancia o los extractos
/// pesarían más que el original.
pub fn lines(
    request: &Request,
    hits: &[Hit],
    ranked: &RankedLines,
    try_names: &[String],
    related: impl FnOnce(&[Unit]) -> Annex,
) -> LinesPage {
    let matches = Matches {
        hits,
        ranked,
        try_names,
    };
    if matches.count() == 0 {
        return LinesPage {
            text: no_results(request.out, request.tally),
            ..LinesPage::default()
        };
    }
    let raw_chars = request.out.found.raw_chars();
    let budgets = match request.policy {
        Policy::Reduce(total) => Some(SearchBudgets::split(request.limits, total)),
        Policy::Answer if !request.intent.has_ranking_words() => {
            // la memoria de archivos vale también sin --words: los anexos parten de los mejores
            let best = ranked.units.len().min(request.limits.max_candidates);
            let annex = related(&ranked.units[..best]);
            return reordered_lines(request, &matches, annex);
        }
        Policy::Answer => Proportional::search_budgets(request.limits, tokens_for(raw_chars)),
    };
    // por debajo del piso no se recorta por porcentaje; igual rige max_tokens
    let ceiling = request.limits.max_tokens;
    let budgets = budgets.unwrap_or(SearchBudgets {
        high_tokens: ceiling,
        rest_tokens: ceiling,
        total_tokens: ceiling,
    });
    let staged = staged_lines(request, &matches, budgets, related);
    // los anexos no cuentan y se conservan: son lo que la IA no tendría
    if request.policy == Policy::Answer && raw_chars > 0 && staged.excerpt_chars > raw_chars {
        return reordered_lines(request, &matches, staged.annex);
    }
    staged.page
}

/// La página en dos etapas, con lo que hace falta para decidir si conviene.
struct Staged {
    page: LinesPage,
    /// Caracteres de la página sin los anexos.
    excerpt_chars: usize,
    annex: Annex,
}

fn staged_lines(
    request: &Request,
    matches: &Matches,
    budgets: SearchBudgets,
    related: impl FnOnce(&[Unit]) -> Annex,
) -> Staged {
    let mut page = Page::with_budget(budgets.total_tokens);
    let high = high_stage(
        &mut page,
        request,
        matches,
        chars_for(budgets.high_tokens),
        related,
    );
    let listed = low_stage(
        &mut page,
        request,
        matches,
        &high,
        chars_for(budgets.rest_tokens),
    );
    let visible: BTreeSet<usize> = high.shown.iter().chain(&listed).copied().collect();
    let shown_files: BTreeSet<&str> = visible
        .iter()
        .filter(|&&i| !matches.hits[i].context)
        .map(|&i| matches.hits[i].path.as_str())
        .collect();
    crate::stats::note_page(shown_files.len(), high.top.len());
    let left: Vec<usize> = matches
        .in_order()
        .filter(|i| !visible.contains(i))
        .collect();
    search_foot(&mut page, request, matches, &left);
    let text = page.finish();
    Staged {
        excerpt_chars: text.chars().count() - high.annex_chars,
        page: LinesPage {
            text,
            shown: shown_files.into_iter().map(str::to_owned).collect(),
            top: high.top,
            suggested: high.suggested,
        },
        annex: high.annex,
    }
}

/// Lo que dejó la etapa alta.
#[derive(Default)]
struct HighStage {
    /// Índices de las coincidencias a la vista.
    shown: BTreeSet<usize>,
    /// Archivo de cada bloque mostrado.
    top: Vec<String>,
    annex: Annex,
    /// Lo que ocupa el anexo en la página (0 si no entró).
    annex_chars: usize,
    suggested: Vec<String>,
}

fn high_stage(
    page: &mut Page,
    request: &Request,
    matches: &Matches,
    content_chars: usize,
    related: impl FnOnce(&[Unit]) -> Annex,
) -> HighStage {
    let head = |count: usize| format!("-- high relevance ({count} of {}):\n", matches.totals());
    let room = content_chars.min(
        page.total_chars
            .saturating_sub(head(matches.count()).chars().count()),
    );
    let (high, shown, visible) = high_relevance(
        &matches.ranked.units,
        matches.hits,
        request.intent,
        request.limits.max_candidates,
        room,
    );
    if visible.is_empty() {
        return HighStage::default();
    }
    let in_high = shown.iter().filter(|&&i| !matches.hits[i].context).count();
    page.set_body(head(in_high) + &high);
    let annex = related(&visible);
    let without_annex = page.body_chars;
    let annex_shown = page.push_annex(&annex);
    HighStage {
        shown,
        top: visible.iter().map(|u| u.path.clone()).collect(),
        annex_chars: page.body_chars - without_annex,
        suggested: if annex_shown {
            annex.suggested.clone()
        } else {
            vec![]
        },
        annex,
    }
}

/// Etapa baja: las coincidencias que superan el freno de relevancia y caben en `room`, en el
/// formato de la herramienta. Devuelve los índices listados.
fn low_stage(
    page: &mut Page,
    request: &Request,
    matches: &Matches,
    high: &HighStage,
    room: usize,
) -> Vec<usize> {
    let best_score = matches.ranked.units.first().map_or(0.0, |u| u.score);
    let eligible: Vec<usize> = matches
        .ranked
        .units
        .iter()
        .filter(|u| {
            !request.intent.has_ranking_words()
                || u.related
                || !below_knee(u.score, best_score, LOW_KNEE)
        })
        .flat_map(|u| u.hits.iter().copied())
        .filter(|&i| !matches.hits[i].context && !high.shown.contains(&i))
        .collect();
    let head = if high.top.is_empty() {
        format!("-- {}:\n", matches.totals())
    } else {
        "-- low relevance:\n".to_owned()
    };
    let mut listed = vec![];
    if room == 0 || eligible.is_empty() || !page.fits(&head) {
        return listed;
    }
    page.push(&head);
    let mut used = 0;
    for i in eligible {
        let h = &matches.hits[i];
        let line = format!("{}:{}:{}\n", h.path, h.line, clip(h.text.trim_end(), 160));
        let len = line.chars().count();
        if used + len > room || !page.fits(&line) {
            break;
        }
        page.push(&line);
        used += len;
        listed.push(i);
    }
    listed
}

/// Pie de una búsqueda: lo omitido, lo que quedó afuera y lo común.
fn search_foot(page: &mut Page, request: &Request, matches: &Matches, left: &[usize]) {
    let omitted = matches.ranked.omitted_files;
    if let Some(line) = omitted_line(omitted, ("file", "files"), request.intent) {
        page.foot.push(line);
    }
    if !left.is_empty() {
        page.foot.push(more_matches(matches.hits, left));
    }
    common_foot(
        page,
        request.out,
        request.max_lines,
        request.tally,
        matches.try_names,
    );
}

/// Coincidencias en el formato de la herramienta (`archivo:línea:texto`), reordenadas, acotadas
/// al techo indicativo `max_tokens` y seguidas de `annex`.
fn reordered_lines(request: &Request, matches: &Matches, annex: Annex) -> LinesPage {
    let limits = request.limits;
    let ordered: Vec<usize> = matches.in_order().collect();
    let lines = ordered.iter().map(|&i| {
        let h = &matches.hits[i];
        let text = clip(h.text.trim_end(), LINE_CHARS);
        format!("{}:{}:{text}", h.path, h.line)
    });
    let taken = take_lines(
        lines,
        limits.max_tokens.saturating_sub(FOOTER_TOKENS).max(1),
    );

    let mut page = Page::with_budget(limits.max_tokens);
    page.set_body(taken.text);
    let mut shown_files: BTreeSet<&str> = BTreeSet::new();
    let mut top: Vec<String> = vec![];
    for &i in &ordered[..taken.lines] {
        let path = matches.hits[i].path.as_str();
        if shown_files.insert(path) && top.len() < limits.max_candidates {
            top.push(path.to_owned());
        }
    }
    let suggested = if page.push_annex(&annex) {
        annex.suggested
    } else {
        vec![]
    };
    crate::stats::note_page(shown_files.len(), 0);
    search_foot(&mut page, request, matches, &ordered[taken.lines..]);
    LinesPage {
        text: page.finish(),
        shown: shown_files.into_iter().map(str::to_owned).collect(),
        top,
        suggested,
    }
}

/// `-- N more matches in F files`: lo que quedó afuera por tope.
fn more_matches(hits: &[Hit], left: &[usize]) -> String {
    let files: BTreeSet<&str> = left.iter().map(|&i| hits[i].path.as_str()).collect();
    format!(
        "-- {} more {} in {} (narrow with -g, a path or --words)",
        left.len(),
        if left.len() == 1 { "match" } else { "matches" },
        plural(files.len(), "file", "files")
    )
}

/// Etapa alta: los bloques de mayor puntaje que superan el freno de relevancia y entran en `room`.
/// Devuelve el texto, los índices de `hits` que quedaron a la vista y las unidades mostradas.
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
    let best_score = units.first().map_or(0.0, |u| u.score);
    for unit in units {
        if visible.len() >= max_candidates {
            break;
        }
        // Freno de relevancia: tras incluir el mejor bloque, frena cuando el puntaje cae fuerte.
        if !visible.is_empty()
            && intent.has_ranking_words()
            && below_knee(unit.score, best_score, KNEE)
        {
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
/// `head` como mensaje de la etapa. Devuelve la página y los índices de `items` a la vista (al
/// agrupar por carpeta no son los primeros).
pub fn paths(
    request: &Request,
    head: &str,
    items: &[String],
    omitted: Option<String>,
) -> (String, Vec<usize>) {
    if items.is_empty() && omitted.is_none() {
        return (no_results(request.out, request.tally), vec![]);
    }
    let limits = request.limits;
    let raw_chars = request.out.found.raw_chars();
    let raw_tokens = tokens_for(raw_chars);
    // sin --words ni --weight no hay nada que recortar por relevancia: rige el techo de
    // seguridad y, al superarlo, se agrupa para mostrar el árbol
    let unfiltered = request.policy == Policy::Answer && !request.intent.has_ranking_words();
    let ceiling = match request.policy {
        Policy::Reduce(tokens) => tokens,
        Policy::Answer if unfiltered => limits.max_tokens,
        Policy::Answer => {
            Proportional::list_ceiling(limits, raw_tokens).unwrap_or(limits.max_tokens)
        }
    };

    let mut page = Page::with_budget(ceiling);
    let shown = if unfiltered && raw_tokens > ceiling {
        grouped_body(&mut page, head, items, ceiling)
    } else {
        listed_body(&mut page, head, items, !unfiltered)
    };
    crate::stats::note_page(shown.len(), 0);
    if let Some(line) = omitted {
        page.foot.insert(0, line);
    }
    common_foot(
        &mut page,
        request.out,
        request.max_lines,
        request.tally,
        &[],
    );
    let formatted = page.finish();

    if unfiltered || request.policy != Policy::Answer || raw_chars == 0 {
        return (formatted, shown);
    }
    let text = keep_if_smaller(formatted, raw_chars, || {
        let cap = limits.max_tokens.saturating_sub(FOOTER_TOKENS).max(1);
        take_lines(items, cap).text
    });
    (text, shown)
}

/// El listado agrupado por carpeta; devuelve los índices nombrados.
fn grouped_body(page: &mut Page, head: &str, items: &[String], ceiling: usize) -> Vec<usize> {
    let grouped = group_paths::grouped(items, ceiling.saturating_sub(FOOTER_TOKENS).max(1));
    page.set_body(format!("{head}\n{}", grouped.text));
    grouped.shown
}

/// Una línea por elemento; con `bounded`, hasta donde entre (al menos uno). Lo que queda afuera
/// se cuenta en el pie.
fn listed_body(page: &mut Page, head: &str, items: &[String], bounded: bool) -> Vec<usize> {
    page.set_body(format!("{head}\n"));
    let mut listed = 0;
    for item in items {
        let line = format!("{}\n", clip(item, LINE_CHARS));
        if bounded && listed > 0 && !page.fits(&line) {
            break;
        }
        page.push(&line);
        listed += 1;
    }
    if listed < items.len() {
        page.foot.push(format!(
            "-- {} more (narrow with a path, a pattern or --words)",
            items.len() - listed
        ));
    }
    (0..listed).collect()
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
            "-- no other results than those shown {ago}; change the pattern, the folder or --words\n"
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
        "-- {} already shown {ago}, now last: {names}\n",
        plural(paths.len(), "file", "files")
    )
}

/// `cat`/`head`/`tail`/`sed -n`/`Get-Content` sin `--words`: el contenido limpio completo
/// mientras no supere el techo indicativo `output.max_tokens`.
pub fn content_plain(out: &Output, c: &Content, limits: &Limits) -> String {
    let ceiling = limits.max_tokens.saturating_sub(FOOTER_TOKENS).max(1);
    let taken = take_lines(&c.lines, ceiling);
    let shown = taken.lines;
    let mut s = taken.text;
    if taken.clipped {
        s.push_str(&format!(
            "-- line {} cut at the ceiling; use --words to get only what answers\n",
            c.first_line
        ));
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
        if c.path.as_deref().is_some_and(has_headings)
            && let Some(sections) = remaining_headings(&c.lines[shown..])
        {
            s.push_str(&sections);
            s.push('\n');
        }
    }
    for n in &out.notes {
        s.push_str(n);
        s.push('\n');
    }
    s
}

/// Markdown, o un documento que se lee como Markdown: en el código, `#` no es un título.
fn has_headings(path: &str) -> bool {
    let path = Path::new(path);
    crate::content::office::Kind::of(&path.to_string_lossy()).is_some()
        || path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "md" | "markdown" | "mdx"))
}

/// Índice breve de encabezados Markdown/Office que quedaron después del corte.
fn remaining_headings(lines: &[String]) -> Option<String> {
    let mut titles: Vec<&str> = vec![];
    let mut in_code = false;
    for line in lines {
        let trimmed = line.trim();
        in_code ^= trimmed.starts_with("```");
        if !in_code && let Some(rest) = trimmed.strip_prefix('#') {
            let title = rest.trim_start_matches('#').trim();
            if !title.is_empty() && !titles.contains(&title) {
                titles.push(title);
                if titles.len() >= 8 {
                    break;
                }
            }
        }
    }
    if titles.is_empty() {
        return None;
    }
    Some(clip(
        &format!("-- other sections: {}", titles.join(" | ")),
        LINE_CHARS,
    ))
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

/// Lectura con `--words`: guiada por matching y relevancia (sin tope chico de tokens), acotada al
/// techo indicativo `output.max_tokens`, con refuerzos compactos en `-- low relevance:` y la
/// guarda [`keep_if_smaller`].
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
    let mut page = Page::with_budget(limits.max_tokens);
    let from = c.first_line;
    let to = from + c.lines.len().saturating_sub(1) as u32;
    let header = |count| {
        format!(
            "-- high relevance ({} of {path}):\n",
            plural(count, "part", "parts")
        )
    };
    let room = page
        .total_chars
        .saturating_sub(header(parts.len()).chars().count());
    let best_score = parts.first().map_or(0.0, |r| r.score);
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
        let weak = level1 > 0 && below_knee(r.score, best_score, KNEE);
        if weak || level1 >= limits.max_candidates {
            rest.push(format!("{path}:{a}-{b}{symbol}"));
            continue;
        }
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
        if block.chars().count() <= left {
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
        let rest_cap = chars_for(DOC_REINFORCEMENT_TOKENS);
        let mut rest_used = 0;
        let head = "-- low relevance:\n";
        if page.fits(head) {
            page.push(head);
            let mut listed = 0;
            for r in &rest {
                let line = format!("{r}\n");
                let len = line.chars().count();
                if rest_used + len > rest_cap || !page.fits(&line) {
                    break;
                }
                page.push(&line);
                rest_used += len;
                listed += 1;
            }
            if listed < rest.len() {
                page.foot
                    .push(format!("-- {} more parts", rest.len() - listed));
            }
        }
    }
    if let Some(line) = omitted_line(omitted, ("part", "parts"), intent) {
        page.foot.insert(0, line);
    }
    common_foot(&mut page, out, 0, tally, &[]);
    let formatted = page.finish();
    let raw_chars = out.found.raw_chars();
    if raw_chars > 0 {
        keep_if_smaller(formatted, raw_chars, || {
            let mut foot = vec![];
            strikes_foot(&mut foot, tally, &[]);
            let mut plain = content_plain(out, c, limits);
            foot.iter()
                .for_each(|line| plain.push_str(&format!("{line}\n")));
            plain
        })
    } else {
        formatted
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::found::Found;

    /// El pedido de una respuesta de Unicorn, sin strikes.
    fn answer<'a>(out: &'a Output, intent: &'a Intent, limits: &'a Limits) -> Request<'a> {
        Request {
            out,
            intent,
            limits,
            max_lines: 100,
            tally: &Tally::NEUTRAL,
            policy: Policy::Answer,
        }
    }

    /// Una página con suficientes coincidencias como para que la salida con extractos sea menor
    /// al crudo y el anexo de `annex_line` que sugiere `b.rs` pueda entrar o quedar afuera.
    fn page_with_annex(annex_line: &str) -> LinesPage {
        let mut hits = vec![Hit {
            path: "a.rs".into(),
            line: 3,
            text: "fn decode() {}".into(),
            context: false,
        }];
        let mut units = vec![Unit {
            path: "a.rs".into(),
            lines: [3, 3],
            symbol: None,
            score: 10.0,
            hits: vec![0],
            body: None,
            coverage: 1.0,
            related: true,
        }];
        for i in 1..40 {
            hits.push(Hit {
                path: format!("other_{i}.rs"),
                line: i as u32,
                text: format!("// unrelated filler line number {i} with padding text"),
                context: false,
            });
            units.push(Unit {
                path: format!("other_{i}.rs"),
                lines: [i as u32, i as u32],
                symbol: None,
                score: 0.5,
                hits: vec![i],
                body: None,
                coverage: 0.0,
                related: false,
            });
        }
        let ranked = RankedLines {
            units,
            ranked: vec![],
            omitted_files: 0,
            nothing_related: false,
        };
        let out = Output::new(Found::Lines(hits.clone()), "rg");
        let intent = Intent::new(&["decode".into()], &["decode".into()], &[]);
        lines(
            &answer(&out, &intent, &Limits::default()),
            &hits,
            &ranked,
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
        let huge = format!("-- often used with: {}", "x".repeat(40_000));
        let cut = page_with_annex(&huge);
        assert!(!cut.text.contains("often used with"), "{}", cut.text);
        assert!(cut.suggested.is_empty());
        assert_eq!(cut.top, ["a.rs"]);
    }

    #[test]
    fn lines_without_words_reorders_without_two_stage_cutting() {
        let hits = vec![
            Hit {
                path: "a.rs".into(),
                line: 1,
                text: "fn alpha() {}".into(),
                context: false,
            },
            Hit {
                path: "b.rs".into(),
                line: 2,
                text: "fn beta() {}".into(),
                context: false,
            },
        ];
        let ranked = RankedLines {
            units: vec![
                Unit {
                    path: "b.rs".into(),
                    lines: [2, 2],
                    symbol: None,
                    score: 2.0,
                    hits: vec![1],
                    body: None,
                    coverage: 1.0,
                    related: true,
                },
                Unit {
                    path: "a.rs".into(),
                    lines: [1, 1],
                    symbol: None,
                    score: 1.0,
                    hits: vec![0],
                    body: None,
                    coverage: 1.0,
                    related: true,
                },
            ],
            ranked: vec![],
            omitted_files: 0,
            nothing_related: false,
        };
        let out = Output::new(Found::Lines(hits.clone()), "rg");
        let intent = Intent::new(&["fn".into()], &[], &[]);
        let page = lines(
            &answer(&out, &intent, &Limits::default()),
            &hits,
            &ranked,
            &[],
            |_| Annex::default(),
        );
        assert!(!page.text.contains("-- high relevance"), "{}", page.text);
        assert!(
            page.text.starts_with("b.rs:2:fn beta() {}"),
            "{}",
            page.text
        );
        assert!(page.text.contains("a.rs:1:fn alpha() {}"), "{}", page.text);
    }

    #[test]
    fn content_plain_delivers_medium_document_whole_and_lists_headings_when_cut() {
        let medium = Content {
            path: Some("doc.md".into()),
            first_line: 1,
            lines: (1..=80)
                .map(|i| format!("line {i}: some readable text content here"))
                .collect(),
            total_lines: Some(80),
        };
        let out = Output::new(Found::Content(medium.clone()), "cat");
        let text = content_plain(&out, &medium, &Limits::default());
        assert!(!text.contains("-- cut at line"), "{text}");
        assert!(text.contains("line 80:"), "{text}");

        // Documento enorme que supera max_tokens: corta limpio y lista encabezados restantes.
        let mut huge_lines: Vec<String> = (1..=1200)
            .map(|i| format!("paragraph {i}: {}", "word ".repeat(8)))
            .collect();
        huge_lines.push("# Architecture".into());
        huge_lines.push("## Storage".into());
        let huge = Content {
            path: Some("big.md".into()),
            first_line: 1,
            lines: huge_lines,
            total_lines: Some(1202),
        };
        let out = Output::new(Found::Content(huge.clone()), "cat");
        let text = content_plain(&out, &huge, &Limits::default());
        assert!(text.contains("-- cut at line"), "{text}");
        assert!(
            text.contains("-- other sections: Architecture | Storage"),
            "{text}"
        );
    }

    #[test]
    fn a_small_search_keeps_the_annex_when_the_excerpts_would_weigh_more() {
        let hits = vec![Hit {
            path: "a.rs".into(),
            line: 1,
            text: "fn decode() {}".into(),
            context: false,
        }];
        let ranked = RankedLines {
            units: vec![Unit {
                path: "a.rs".into(),
                lines: [1, 1],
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
        let intent = Intent::new(&["decode".into()], &["decode".into()], &[]);
        let page = lines(
            &answer(&out, &intent, &Limits::default()),
            &hits,
            &ranked,
            &[],
            |_| Annex {
                lines: vec!["-- often used with: b.rs".into()],
                suggested: vec!["b.rs".into()],
            },
        );
        assert_eq!(
            page.text,
            "a.rs:1:fn decode() {}\n-- often used with: b.rs\n"
        );
        assert_eq!(page.suggested, ["b.rs"]);
    }

    #[test]
    fn the_annex_does_not_count_against_the_excerpts_and_needs_no_words() {
        let hits: Vec<Hit> = (0..9)
            .map(|i| Hit {
                path: format!("file_{i}.rs"),
                line: 3,
                text: format!("fn decode_{i}() {{}} // some padding to weigh like a real line"),
                context: false,
            })
            .collect();
        let units = (0..9)
            .map(|i| Unit {
                path: format!("file_{i}.rs"),
                lines: [3, 3],
                symbol: None,
                score: if i == 0 { 10.0 } else { 0.5 },
                hits: vec![i],
                body: None,
                coverage: 1.0,
                related: i == 0,
            })
            .collect();
        let ranked = RankedLines {
            units,
            ranked: vec![],
            omitted_files: 0,
            nothing_related: false,
        };
        let out = Output::new(Found::Lines(hits.clone()), "rg");
        let annex = format!("-- often used with: {}", "b.rs ".repeat(200));
        let page = |intent: Intent| {
            lines(
                &answer(&out, &intent, &Limits::default()),
                &hits,
                &ranked,
                &[],
                |_| Annex {
                    lines: vec![annex.clone()],
                    suggested: vec!["b.rs".into()],
                },
            )
        };
        let with_words = page(Intent::new(&["decode".into()], &["decode".into()], &[]));
        assert!(
            with_words.text.starts_with("-- high relevance ("),
            "{}",
            with_words.text
        );
        assert!(with_words.text.contains("often used with"));
        let plain = page(Intent::new(&["fn".into()], &[], &[]));
        assert!(plain.text.starts_with("file_0.rs:3:"), "{}", plain.text);
        assert!(plain.text.contains("often used with"), "{}", plain.text);
        assert_eq!(plain.suggested, ["b.rs"]);
    }

    #[test]
    fn code_comments_are_not_listed_as_sections() {
        let code = Content {
            path: Some("big.rs".into()),
            first_line: 1,
            lines: (1..=1200)
                .map(|i| format!("let value_{i} = compute({i}); // padding text here"))
                .chain(["#[derive(Debug)]".into(), "# note".into()])
                .collect(),
            total_lines: Some(1202),
        };
        let out = Output::new(Found::Content(code.clone()), "cat");
        let text = content_plain(&out, &code, &Limits::default());
        assert!(text.contains("-- cut at line"), "{text}");
        assert!(!text.contains("other sections"), "{text}");
    }

    #[test]
    fn a_single_huge_line_is_cut_at_the_ceiling() {
        let minified = Content {
            path: Some("min.json".into()),
            first_line: 1,
            lines: vec!["a".repeat(400_000)],
            total_lines: Some(1),
        };
        let out = Output::new(Found::Content(minified.clone()), "cat");
        let limits = Limits::default();
        let text = content_plain(&out, &minified, &limits);
        assert!(
            text.chars().count() < chars_for(limits.max_tokens),
            "{}",
            text.len()
        );
        assert!(text.contains("-- line 1 cut at the ceiling"));
    }

    #[test]
    fn a_grouped_count_listing_keeps_its_total() {
        let items: Vec<String> = (0..1200)
            .map(|i| format!("src/a_rather_long_module_name_{i}.rs:1"))
            .collect();
        let counts = (0..1200)
            .map(|i| (format!("src/a_rather_long_module_name_{i}.rs"), 1))
            .collect();
        let out = Output::new(Found::Counts(counts), "rg");
        let limits = Limits {
            max_tokens: 1500,
            ..Limits::default()
        };
        let (text, shown) = paths(
            &answer(&out, &Intent::new(&["needle".into()], &[], &[]), &limits),
            "-- 1200 matches in 1200 files (rg):",
            &items,
            None,
        );
        assert!(
            text.starts_with("-- 1200 matches in 1200 files (rg):\n"),
            "{text}"
        );
        assert!(text.contains("(grouped by folder)"), "{text}");
        assert!(!shown.is_empty() && shown.len() < items.len());
    }
}
