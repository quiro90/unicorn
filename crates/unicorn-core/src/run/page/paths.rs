//! Listados: una línea por elemento o, si no entran, agrupados por carpeta.
use super::super::group_paths;
use super::footer::{common_foot, no_results};
use super::{LINE_CHARS, Page, Policy, Request, body_tokens};
use crate::budget::{Proportional, keep_if_smaller, take_lines};
use crate::tokens::{clip, tokens_for};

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
        take_lines(items, body_tokens(limits.max_tokens)).text
    });
    (text, shown)
}

/// El listado agrupado por carpeta; devuelve los índices nombrados.
fn grouped_body(page: &mut Page, head: &str, items: &[String], ceiling: usize) -> Vec<usize> {
    let grouped = group_paths::grouped(items, body_tokens(ceiling));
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
