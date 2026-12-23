//! Los mensajes de una página: lo omitido, los avisos, `TRY`/`STOP`, lo ya visto y los errores.
use super::super::analyze::Intent;
use super::super::found::Output;
use super::super::plural;
use super::super::strikes::{Status, Tally};
use super::{LINE_CHARS, Page};
use crate::memory::recent::ago;
use crate::tokens::clip;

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

/// Qué hacer cuando un tope cortó la búsqueda.
const NARROW: &str = "narrow with -g or a path";

/// Pie común: avisos de la herramienta, corte de la salida, strikes.
pub(super) fn common_foot(page: &mut Page, out: &Output, tally: &Tally, try_names: &[String]) {
    for n in &out.notes {
        page.foot.push(clip(n, LINE_CHARS));
    }
    if let Some(cut) = out.cut {
        page.foot.push(format!("-- output cut at {cut}; {NARROW}"));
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
fn stop_line(tally: &Tally) -> Option<String> {
    tally.stop().then(|| {
        format!(
            "STOP: no useful results in {} searches; answer with what you have or change the approach",
            tally.streak
        )
    })
}

/// Sin resultados: una línea, y el pie de strikes. Si un tope cortó la búsqueda no se sabe si hay
/// resultados, y decir que no los hay sería falso.
pub fn no_results(out: &Output, tally: &Tally) -> String {
    let engine = &out.engine;
    let mut s = match out.cut {
        Some(cut) => format!(
            "-- search not finished: cut at {cut} with no results so far ({engine}); {NARROW}\n"
        ),
        None => format!("-- no results ({engine})\n"),
    };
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
