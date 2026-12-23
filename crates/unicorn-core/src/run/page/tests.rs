use super::*;
use crate::run::analyze::{RankedLines, Unit};
use crate::run::exec;
use crate::run::found::{Content, Cut, Found, Hit};

/// El pedido de una respuesta de Unicorn, sin strikes.
fn answer<'a>(out: &'a Output, intent: &'a Intent, limits: &'a Limits) -> Request<'a> {
    Request {
        out,
        intent,
        limits,
        tally: &Tally::NEUTRAL,
        policy: Policy::Answer,
    }
}

#[test]
fn an_unfinished_search_never_says_there_are_no_results() {
    let intent = Intent::default();
    let limits = Limits::default();
    let mut out = Output::new(Found::Files(vec![]), "built-in rg");
    let page = |out: &Output| paths(&answer(out, &intent, &limits), "", &[], None).0;
    assert_eq!(page(&out), "-- no results (built-in rg)\n");
    out.cut = Some(Cut::Time(std::time::Duration::from_secs(20)));
    assert_eq!(
        page(&out),
        "-- search not finished: cut at the 20 s time limit with no results so far \
         (built-in rg); narrow with -g or a path\n"
    );
}

#[test]
fn the_foot_names_the_limit_that_cut_the_output() {
    let intent = Intent::default();
    let limits = Limits::default();
    let files = vec!["a.rs".to_owned()];
    let mut out = Output::new(Found::Files(files.clone()), "rg");
    out.cut = Some(Cut::Lines(15_000));
    let (text, _) = paths(
        &answer(&out, &intent, &limits),
        "-- 1 file (rg):",
        &files,
        None,
    );
    assert!(
        text.ends_with("-- output cut at 15000 lines; narrow with -g or a path\n"),
        "{text}"
    );
}

#[test]
fn a_direct_command_says_what_stopped_it() {
    let ran = |cut| exec::Ran {
        lines: vec!["a".into()],
        cut,
        ..exec::Ran::default()
    };
    let limits = Limits::default();
    let timed = Some(Cut::Time(std::time::Duration::from_secs(20)));
    let text = direct("find", &ran(timed), &limits);
    assert!(
        text.ends_with("a\n-- stopped at the 20 s time limit\n"),
        "{text}"
    );
    assert!(!direct("find", &ran(None), &limits).contains("stopped"));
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
