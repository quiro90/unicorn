//! La página de una búsqueda: dos etapas (los mejores con su código y el resto como líneas) o las
//! mismas líneas reordenadas.
use std::collections::BTreeSet;

use super::super::analyze::{Intent, RankedLines, Unit, excerpt};
use super::super::found::Hit;
use super::super::plural;
use super::footer::{common_foot, no_results, omitted_line};
use super::rows::{Row, abbreviated};
use super::{LINE_CHARS, Page, Policy, Request, body_tokens};
use crate::budget::{KNEE, Proportional, SearchBudgets, below_knee, take_lines};
use crate::tokens::{chars_for, clip, tokens_for};

/// Freno de relevancia en etapa baja: por debajo de esta fracción del mejor puntaje (si la unidad
/// además no está relacionada) se omite de `-- low relevance:`.
const LOW_KNEE: f32 = 0.15;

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
    let annex_shown = push_annex(page, &annex);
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
    let taken = take_lines(lines, body_tokens(limits.max_tokens));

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
    let suggested = if push_annex(&mut page, &annex) {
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

/// Suma el anexo si tiene algo y entra; lo que no se vio no cuenta como sugerido.
fn push_annex(page: &mut Page, annex: &Annex) -> bool {
    let text: String = annex.lines.iter().map(|line| format!("{line}\n")).collect();
    let shown = !text.is_empty() && page.fits(&text);
    if shown {
        page.push(&text);
    }
    shown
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
    let mut left = room;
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
        let Some((block, body)) = unit_block(unit, hits, intent, visible.len() + 1, left) else {
            continue;
        };
        left -= block.chars().count();
        high.push_str(&block);
        let numbers: BTreeSet<_> = body.iter().map(|(n, _)| *n).collect();
        let visible_hits: Vec<_> = unit
            .hits
            .iter()
            .copied()
            .filter(|&i| numbers.contains(&hits[i].line))
            .collect();
        shown.extend(&visible_hits);
        visible.push(Unit {
            body: Some(body),
            hits: visible_hits,
            ..unit.clone()
        });
    }
    (high, shown, visible)
}

/// El bloque número `number`, con las líneas que muestra: entero si entra en `left` o, si no, con
/// las coincidencias que quepan. `None` si no cabe ninguna.
fn unit_block(
    unit: &Unit,
    hits: &[Hit],
    intent: &Intent,
    number: usize,
    left: usize,
) -> Option<(String, Vec<(u32, String)>)> {
    let symbol = unit
        .symbol
        .as_ref()
        .map_or(String::new(), |s| format!(" {s}"));
    let title = format!(
        "[{number}] {}:{}-{}{symbol}\n",
        unit.path, unit.lines[0], unit.lines[1]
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
    if block.chars().count() <= left {
        return Some((block, body));
    }
    let (short, kept) = abbreviated(&title, best_matches(unit, hits, intent), left)?;
    Some((
        short,
        kept.into_iter().map(|(n, _, text)| (n, text)).collect(),
    ))
}

/// Las coincidencias reales de un bloque: primero una definición exacta y después las de mayor
/// cobertura. El puntaje del bloque no cambia.
fn best_matches(unit: &Unit, hits: &[Hit], intent: &Intent) -> Vec<Row> {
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
    rows.into_iter().map(|(_, row)| row).collect()
}
