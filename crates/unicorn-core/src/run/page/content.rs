//! Contenido leído: entero, o con `--words` solo las partes que responden. También la salida de los
//! comandos que no se rankean.
use std::path::Path;

use super::super::analyze::Intent;
use super::super::exec;
use super::super::found::{Content, Cut, Output};
use super::super::plural;
use super::super::strikes::Tally;
use super::footer::{common_foot, omitted_line, strikes_foot};
use super::rows::{Row, abbreviated};
use super::{LINE_CHARS, Page, body_tokens};
use crate::budget::{KNEE, below_knee, keep_if_smaller, take_lines};
use crate::config::Output as Limits;
use crate::model::Ranked;
use crate::tokens::{chars_for, clip};

/// Tope compacto de refuerzos (`-- low relevance:`) en lectura de documentos con `--words`.
const DOC_REINFORCEMENT_TOKENS: usize = 160;

/// Salida de una herramienta que no se rankea (escrituras, envíos): stdout y stderr tal cual,
/// con el techo indicativo `max_tokens`, y el código de salida si falló.
pub fn direct(name: &str, ran: &exec::Ran, limits: &Limits) -> String {
    let ceiling = body_tokens(limits.max_tokens);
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
    if shown < total {
        s.push_str(&format!("-- cut: {} more lines\n", total - shown));
    }
    if let Some(cut) = ran.cut {
        s.push_str(&format!("-- stopped at {cut}\n"));
    }
    match ran.code {
        Some(0) if total == 0 => s.push_str("-- done, no output\n"),
        Some(0) | None => {}
        Some(code) => s.push_str(&format!("-- exit code {code}\n")),
    }
    s
}

/// `cat`/`head`/`tail`/`sed -n`/`Get-Content` sin `--words`: el contenido limpio completo
/// mientras no supere el techo indicativo `output.max_tokens`.
pub fn content_plain(out: &Output, c: &Content, limits: &Limits) -> String {
    let ceiling = body_tokens(limits.max_tokens);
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
    // el tope de líneas es mayor que el techo, que ya dijo cómo seguir leyendo
    if let Some(cut @ Cut::Time(_)) = out.cut {
        s.push_str(&format!("-- output cut at {cut}\n"));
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
    let header = |count| {
        format!(
            "-- high relevance ({} of {path}):\n",
            plural(count, "part", "parts")
        )
    };
    let mut left = page
        .total_chars
        .saturating_sub(header(parts.len()).chars().count());
    let best_score = parts.first().map_or(0.0, |r| r.score);
    let mut high = String::new();
    let mut level1 = 0;
    let mut rest = vec![];
    for r in parts {
        let part = Part::of(r, c, path);
        let weak = level1 > 0 && below_knee(r.score, best_score, KNEE);
        let block = (!weak && level1 < limits.max_candidates)
            .then(|| part.block(c, intent, level1 + 1, left))
            .flatten();
        match block {
            Some(block) => {
                left -= block.chars().count();
                high.push_str(&block);
                level1 += 1;
            }
            None => rest.push(part.place),
        }
    }
    if level1 > 0 {
        page.set_body(header(level1) + &high);
    }
    crate::stats::note_page(1, level1);
    reinforcements(&mut page, &rest);
    if let Some(line) = omitted_line(omitted, ("part", "parts"), intent) {
        page.foot.insert(0, line);
    }
    common_foot(&mut page, out, tally, &[]);
    let formatted = page.finish();
    let raw_chars = out.found.raw_chars();
    if raw_chars == 0 {
        return formatted;
    }
    keep_if_smaller(formatted, raw_chars, || {
        let mut foot = vec![];
        strikes_foot(&mut foot, tally, &[]);
        let mut plain = content_plain(out, c, limits);
        foot.iter()
            .for_each(|line| plain.push_str(&format!("{line}\n")));
        plain
    })
}

/// Una parte relevante del contenido, recortada a lo que se leyó.
struct Part {
    /// `ruta:desde-hasta símbolo`.
    place: String,
    lines: [u32; 2],
}

impl Part {
    fn of(ranked: &Ranked, c: &Content, path: &str) -> Self {
        let cand = &ranked.candidate;
        let from = c.first_line;
        let to = from + c.lines.len().saturating_sub(1) as u32;
        let [a, b] = cand.origin.lines();
        let (a, b) = (a.max(from), b.min(to));
        let symbol = cand
            .symbol
            .as_deref()
            .map_or(String::new(), |s| format!(" {s}"));
        Self {
            place: format!("{path}:{a}-{b}{symbol}"),
            lines: [a, b],
        }
    }

    /// La parte número `number` con sus líneas: entera si entra en `left` o, si no, abreviada.
    /// `None` si ni así.
    fn block(&self, c: &Content, intent: &Intent, number: usize, left: usize) -> Option<String> {
        let title = format!("[{number}] {}\n", self.place);
        let rows: Vec<(f32, Row)> = (self.lines[0]..=self.lines[1])
            .map(|n| {
                let text = &c.lines[(n - c.first_line) as usize];
                let coverage = intent.coverage("", text);
                let answers = !intent.words.is_empty() && coverage > 0.0;
                let sep = if answers { ':' } else { '-' };
                (coverage, (n, sep, clip(text, LINE_CHARS)))
            })
            .collect();
        let mut block = title.clone();
        for (_, (n, sep, text)) in &rows {
            block.push_str(&format!("{n}{sep}{text}\n"));
        }
        if block.chars().count() <= left {
            return Some(block);
        }
        abbreviated(&title, by_coverage(rows), left).map(|(short, _)| short)
    }
}

/// Las líneas con las palabras, de mayor cobertura a menor, y la primera (la firma) para orientar;
/// sin palabras en el rango, solo la firma.
fn by_coverage(rows: Vec<(f32, Row)>) -> Vec<Row> {
    let first = rows.first().map(|(_, r)| r.clone());
    let mut hit: Vec<_> = rows.into_iter().filter(|(_, r)| r.1 == ':').collect();
    hit.sort_by(|(a, ra), (b, rb)| b.total_cmp(a).then(ra.0.cmp(&rb.0)));
    let mut ordered: Vec<Row> = hit.into_iter().map(|(_, r)| r).collect();
    if let Some(first) = first.filter(|f| !ordered.iter().any(|r| r.0 == f.0)) {
        ordered.push(first);
    }
    ordered
}

/// `-- low relevance:` con las partes que quedaron afuera, hasta [`DOC_REINFORCEMENT_TOKENS`].
fn reinforcements(page: &mut Page, rest: &[String]) {
    let head = "-- low relevance:\n";
    if rest.is_empty() || !page.fits(head) {
        return;
    }
    page.push(head);
    let mut room = chars_for(DOC_REINFORCEMENT_TOKENS);
    let mut listed = 0;
    for place in rest {
        let line = format!("{place}\n");
        let len = line.chars().count();
        if len > room || !page.fits(&line) {
            break;
        }
        page.push(&line);
        room -= len;
        listed += 1;
    }
    if listed < rest.len() {
        page.foot
            .push(format!("-- {} more parts", rest.len() - listed));
    }
}
