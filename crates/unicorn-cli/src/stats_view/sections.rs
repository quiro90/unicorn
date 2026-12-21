//! Las secciones de la ventana: cada una es un título (es/en) y sus métricas.
use unicorn_core::stats::{self, Project, Usage};

use super::layout::{Line, Style, Window, line};
use super::text::{Lang, date};

type Metrics = fn(&Project, Lang) -> Vec<Line>;

/// Las secciones, en orden: título en español, en inglés y sus métricas.
const SECTIONS: [(&str, &str, Metrics); 7] = [
    ("Consultas", "Queries", queries),
    ("Tiempo", "Time", time),
    ("Por consulta", "Per query", per_query),
    ("Tokens entregados", "Tokens delivered", tokens_out),
    ("Tokens ahorrados", "Tokens saved", tokens_saved),
    ("Caché", "Cache", cache),
    ("Índice", "Index", index),
];

fn metric(text: impl Into<String>) -> Line {
    line(Style::Metric, text)
}

fn note(text: impl Into<String>) -> Line {
    line(Style::Note, text)
}

/// Promedio por consulta.
fn per_q(p: &Project, total: u64) -> f64 {
    total as f64 / p.queries.max(1) as f64
}

/// Cabecera y secciones de `p`; con `list` (`--all`), también una línea por proyecto.
pub(super) fn window(p: &Project, lang: Lang, scope: &str, list: &[(String, &Project)]) -> Window {
    let head = vec![
        line(Style::Header, "🦄 Unicorn · stats"),
        note(format!(
            "{scope} · {} {}",
            lang.t("desde", "since"),
            date(p.since)
        )),
        note(lang.t(
            "Búsquedas locales: qué tan rápido y cuánto texto se ahorró tu agente.",
            "Local searches: how fast, and how much text your agent didn't have to read.",
        )),
    ];
    let mut body = vec![];
    let mut section = |title: &str, metrics: Vec<Line>| {
        body.push(metric(""));
        body.push(line(Style::Title, title));
        body.extend(metrics);
    };
    for (es, en, metrics) in SECTIONS {
        section(lang.t(es, en), metrics(p, lang));
    }
    if !list.is_empty() {
        section(lang.t("Proyectos", "Projects"), projects(list, lang));
    }
    Window { head, body }
}

fn queries(p: &Project, lang: Lang) -> Vec<Line> {
    let (min, max) = p.tries_range();
    vec![
        metric(format!(
            "{} {} {} {}",
            lang.compact(p.queries),
            lang.t("en", "in"),
            lang.compact(p.searches),
            lang.t("búsquedas", "searches")
        )),
        metric(format!(
            "{} {} ({} {min}, {} {max})",
            lang.dec(p.queries as f64 / p.searches.max(1) as f64),
            lang.t("intentos por búsqueda", "tries per search"),
            lang.t("mín", "min"),
            lang.t("máx", "max"),
        )),
    ]
}

fn time(p: &Project, lang: Lang) -> Vec<Line> {
    let p95 = match p.p95_ms() {
        Some(u64::MAX) => format!(" · p95 > {}", lang.ms(stats::BUCKETS_MS[14])),
        Some(ms) => format!(" · p95 ≤ {}", lang.ms(ms)),
        None => String::new(),
    };
    vec![metric(format!(
        "{} {}{p95}",
        lang.ms(per_q(p, p.ms_total).round() as u64),
        lang.t("promedio", "average")
    ))]
}

fn per_query(p: &Project, lang: Lang) -> Vec<Line> {
    vec![metric(format!(
        "{} {} · {} {}",
        lang.dec(per_q(p, p.files)),
        lang.t("archivos", "files"),
        lang.dec(per_q(p, p.parts)),
        lang.t("fragmentos", "snippets")
    ))]
}

fn tokens_out(p: &Project, lang: Lang) -> Vec<Line> {
    let out = p.queries_usage().out;
    vec![metric(format!(
        "~{} ({} ~{} {})",
        lang.compact(out),
        lang.t("promedio", "average"),
        lang.compact(per_q(p, out).round() as u64),
        lang.t("por consulta", "per query")
    ))]
}

/// Lo ahorrado frente a lo que habría dado cada herramienta sola: el total y, debajo, cada tipo
/// usado (también los que no ahorran: eso también es información).
fn tokens_saved(p: &Project, lang: Lang) -> Vec<Line> {
    let total = p.usage();
    if total.calls == 0 {
        return vec![metric(lang.t("nada todavía", "nothing yet"))];
    }
    let mut lines = vec![metric(format!(
        "{} {}",
        amount(&total, lang),
        lang.t(
            "de lo que habría recibido",
            "of what it would have received"
        )
    ))];
    lines.extend(p.kinds.iter().map(|(kind, u)| {
        note(format!(
            "{}: {} ({} {})",
            lang.kind(*kind),
            amount(u, lang),
            lang.compact(u.calls),
            if u.calls == 1 {
                lang.t("llamada", "call")
            } else {
                lang.t("llamadas", "calls")
            }
        ))
    }));
    lines
}

/// `~1,9 M · 82 %`: tokens ahorrados y su porcentaje del crudo.
fn amount(u: &Usage, lang: Lang) -> String {
    format!("~{} · {} %", lang.compact(u.saved()), u.saved_pct())
}

fn cache(p: &Project, lang: Lang) -> Vec<Line> {
    let lookups = p.cache_hit + p.cache_miss;
    vec![metric(
        match (p.cache_hit * 100 + lookups / 2).checked_div(lookups) {
            None => lang.t("sin uso todavía", "not used yet").to_owned(),
            Some(pct) => format!(
                "{pct} % {} ({} {} {})",
                lang.t("aciertos", "hits"),
                lang.compact(p.cache_hit),
                lang.t("de", "of"),
                lang.compact(lookups)
            ),
        },
    )]
}

fn index(p: &Project, lang: Lang) -> Vec<Line> {
    vec![metric(match p.index_runs {
        0 => lang
            .t(
                "sin actualizaciones (unicorn admin index)",
                "no updates yet (unicorn admin index)",
            )
            .to_owned(),
        n => format!(
            "{n} {} · {} {}",
            if n == 1 {
                lang.t("actualización", "update")
            } else {
                lang.t("actualizaciones", "updates")
            },
            lang.ms(p.index_ms / n),
            lang.t("promedio", "average")
        ),
    })]
}

fn projects(list: &[(String, &Project)], lang: Lang) -> Vec<Line> {
    list.iter()
        .map(|(name, p)| {
            metric(format!(
                "{name} · {} {} · {}",
                lang.compact(p.queries),
                lang.t("consultas", "queries"),
                date(p.last.max(p.since))
            ))
        })
        .collect()
}
