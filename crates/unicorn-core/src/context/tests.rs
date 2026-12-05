use super::*;
use crate::render::{render_compact, render_json};
use crate::tokens::estimate_tokens;

fn cand(path: &str, start: u32, n: u32) -> Candidate {
    Candidate {
        origin: Origin::local(path, start, start + n - 1),
        content: (0..n)
            .map(|i| format!("let value_{i} = compute({i});"))
            .collect::<Vec<_>>()
            .join("\n"),
        symbol: Some("f".into()),
        kind: Some("function".into()),
        matches: vec!["value".into()],
        signature: None,
        name_match: false,
        decl_line: start,
        members: vec![],
    }
}
/// Salida compact con la cabecera completa (la de `--detail full`).
fn full(r: &Response) -> String {
    render_compact(&Response {
        verbose: true,
        ..r.clone()
    })
}

fn ranked(c: Candidate, score: f32) -> Ranked {
    Ranked {
        candidate: c,
        score,
        relevance: Relevance::from_score(score),
        present: vec![],
        boost: 0.0,
    }
}
fn retrieved(v: Vec<Ranked>) -> Retrieved {
    let files = v
        .iter()
        .map(|r| r.candidate.origin.path().to_owned())
        .collect::<HashSet<_>>()
        .len();
    Retrieved {
        ranked: v,
        files_found: files,
        low_confidence: false,
        terms: vec![],
        expanded: vec![],
        route: Route::Text,
        token_cap: None,
        content_cap: None,
        warnings: vec![],
        stale: 0,
        sources: vec![],
        filters: None,
        partial: false,
        similar: vec![],
    }
}
fn many(n: usize, lines: u32) -> Retrieved {
    retrieved(
        (0..n)
            .map(|i| {
                ranked(
                    cand(&format!("src/f{i}.rs"), 1, lines),
                    0.9 - i as f32 * 0.01,
                )
            })
            .collect(),
    )
}

#[test]
fn empty_status() {
    let q = Query::new("x");
    let r = build_context(&q, Retrieved::default());
    assert_eq!(r.status, Status::Empty);
    assert_eq!(r.schema_version, 6);
    assert!(render_json(&r).contains("\"status\":\"empty\""));
}

#[test]
fn token_budget_30x50() {
    let mut q = Query::new("x");
    q.limits.max_tokens = 1000;
    q.limits.max_files = 100;
    q.limits.max_fragments = 100;
    let r = build_context(&q, many(30, 50));
    let out = full(&r);
    assert!(estimate_tokens(&render_compact(&r)) <= 1000);
    assert_eq!(r.limit, Some(LimitKind::Chars));
    assert_eq!(r.status, Status::Truncated);
    assert!(!r.fragments.is_empty());
    assert_eq!(r.omitted_count, 30 - r.fragments.len());
    assert_eq!(r.omitted.len(), 5);
    assert!(out.contains(&format!("(+{})", r.omitted_count - 5)));
    assert_eq!(r.chars.used, render_compact(&r).chars().count());
}

#[test]
fn max_chars_is_stricter() {
    let mut q = Query::new("x");
    q.limits.max_chars = Some(1200);
    let r = build_context(&q, many(10, 50));
    assert!(render_compact(&r).chars().count() <= 1200);
    assert_eq!(r.limit, Some(LimitKind::Chars));
}

#[test]
fn max_files_two_of_three() {
    let mut q = Query::new("x");
    q.limits.max_files = 2;
    let v = vec![
        ranked(cand("a.rs", 1, 5), 0.9),
        ranked(cand("b.rs", 1, 5), 0.89),
        ranked(cand("c.rs", 1, 5), 0.88),
        ranked(cand("a.rs", 20, 5), 0.87), // archivo ya incluido: sigue entrando
    ];
    let r = build_context(&q, retrieved(v));
    let paths: HashSet<_> = r.fragments.iter().map(|f| f.origin.path()).collect();
    assert_eq!(paths, HashSet::from(["a.rs", "b.rs"]));
    assert_eq!(r.fragments.len(), 3);
    assert_eq!(r.limit, Some(LimitKind::Files));
    assert_eq!(
        r.files,
        Count {
            delivered: 2,
            found: 3
        }
    );
    assert_eq!(r.omitted_count, 1);
    assert!(r.omitted[0].starts_with("c.rs:1-5"));
}

#[test]
fn max_fragments_stops() {
    let mut q = Query::new("x");
    q.limits.max_fragments = 2;
    let r = build_context(&q, many(5, 3));
    assert_eq!(r.fragments.len(), 2);
    assert_eq!(r.limit, Some(LimitKind::Fragments));
    assert_eq!(r.omitted_count, 3);
    assert_eq!(
        r.fragments_count,
        Count {
            delivered: 2,
            found: 5
        }
    );
}

#[test]
fn fragment_truncated_at_80_lines() {
    let q = Query::new("x");
    let r = build_context(&q, retrieved(vec![ranked(cand("a.rs", 10, 200), 0.9)]));
    let f = &r.fragments[0];
    assert!(f.truncated);
    assert_eq!(f.content.as_ref().unwrap().lines().count(), 80);
    assert_eq!(f.lines(), [10, 89]);
    assert_eq!(r.status, Status::Truncated);
    assert_eq!(r.limit, None);
}

#[test]
fn min_score_discards_without_omitting() {
    let mut q = Query::new("x");
    q.limits.min_score = Some(0.5);
    let v = vec![
        ranked(cand("a.rs", 1, 3), 0.9),
        ranked(cand("b.rs", 1, 3), 0.2),
    ];
    let r = build_context(&q, retrieved(v));
    assert_eq!(r.fragments.len(), 1);
    assert_eq!(r.omitted_count, 0);
    assert_eq!(r.status, Status::Ok);
}

#[test]
fn refs_has_no_content() {
    let mut q = Query::new("x");
    q.limits.detail = Detail::Refs;
    let r = build_context(&q, many(2, 50));
    assert!(
        r.fragments
            .iter()
            .all(|f| f.content.is_none() && !f.truncated)
    );
    assert_eq!(r.fragments[0].lines(), [1, 50]);
    assert!(!render_json(&r).contains("\"content\""));
}

#[test]
fn full_once_per_file() {
    let mut q = Query::new("x");
    q.limits.detail = Detail::Full;
    let v = vec![
        ranked(cand("a.rs", 1, 10), 0.9),
        ranked(cand("a.rs", 30, 5), 0.8),
    ];
    let r = build_context(&q, retrieved(v));
    assert_eq!(r.fragments.len(), 1);
    assert_eq!(r.omitted_count, 0);
}

#[test]
fn low_confidence_status() {
    let q = Query::new("x");
    let mut rt = many(1, 3);
    rt.low_confidence = true;
    assert_eq!(build_context(&q, rt).status, Status::Weak);
}

#[test]
fn compact_snapshot() {
    let q = Query::new("opacity");
    let c = Candidate {
        origin: Origin::local("a/layer.rs", 45, 46),
        content: "fn set_opacity() {\n}".into(),
        symbol: Some("Layer.set_opacity".into()),
        kind: Some("method".into()),
        matches: vec!["opacity".into(), "layer".into()],
        signature: Some("fn set_opacity()".into()),
        name_match: true,
        decl_line: 45,
        members: vec![],
    };
    let r = build_context(&q, retrieved(vec![ranked(c, 0.92)]));
    let out = full(&r);
    // líneas numeradas; sin `sig:` porque el contenido ya empieza por la declaración
    let expected = format!(
        "QUERY: opacity\nSTATUS: ok  ROUTE: text\nFILES: 1/1  FRAGMENTS: 1/1  CHARS: {}/6000  LIMIT: none\n\
         [1] a/layer.rs:45-46 Layer.set_opacity (method) high [opacity,layer]\n\
         45 fn set_opacity() {{\n46 }}\n",
        r.chars.used
    );
    assert_eq!(out, expected);
}

#[test]
fn sig_when_content_is_missing_or_skips_the_declaration() {
    let mut q = Query::new("x");
    q.limits.detail = Detail::Refs;
    let mut c = cand("a.rs", 10, 3);
    c.signature = Some("fn f(a: u32)".into());
    c.decl_line = 10;
    let r = build_context(&q, retrieved(vec![ranked(c.clone(), 0.9)]));
    let out = render_compact(&r);
    // sin contenido: la firma, o las líneas coincidentes que la reemplazan
    assert!(
        out.contains("\nsig: fn f(a: u32)\n") || !r.fragments[0].hits.is_empty(),
        "{out}"
    );
    // ventana que arranca después de la declaración: `sig:` y números reales
    q.limits.detail = Detail::Auto;
    c.origin.set_lines([50, 52]);
    c.decl_line = 10;
    let out = render_compact(&build_context(&q, retrieved(vec![ranked(c, 0.9)])));
    assert!(out.contains("sig: fn f(a: u32)\n50 let value_0"), "{out}");
    assert!(out.contains("\n52 let value_2"), "{out}");
}

#[test]
fn refs_link_fragments_that_mention_each_other() {
    let q = Query::new("x");
    let mut a = cand("a.rs", 1, 2);
    a.symbol = Some("Layer::set_opacity".into());
    a.content = "fn set_opacity() {\n    clamp_unit(x);\n}".into();
    let mut b = cand("b.rs", 1, 2);
    b.symbol = Some("clamp_unit".into());
    b.content = "fn clamp_unit() {}".into();
    let r = build_context(&q, retrieved(vec![ranked(a, 0.9), ranked(b, 0.88)]));
    assert_eq!(r.fragments[0].refs, vec![2]);
    assert!(r.fragments[1].refs.is_empty());
    let out = render_compact(&r);
    assert!(out.contains("high [value] refs:[2]"), "{out}");
    assert!(render_json(&r).contains("\"refs\":[2]"));
}

#[test]
fn auto_gives_content_only_to_top3() {
    let q = Query::new("v");
    let v = (0..5)
        .map(|i| ranked(cand(&format!("f{i}.rs"), 1, 3), 0.9))
        .collect();
    let r = build_context(&q, retrieved(v));
    let with: Vec<bool> = r.fragments.iter().map(|f| f.content.is_some()).collect();
    assert_eq!(with, [true, true, true, false, false]);
}

#[test]
fn default_min_score_counts_low_and_falls_back_to_refs() {
    let q = Query::new("v");
    // una media y dos bajas: entrega la media, cuenta 2 en LOW
    let v = vec![
        ranked(cand("a.rs", 1, 3), 0.5),
        ranked(cand("b.rs", 1, 3), 0.2),
        ranked(cand("c.rs", 1, 3), 0.1),
    ];
    let r = build_context(&q, retrieved(v));
    assert_eq!(r.fragments.len(), 1);
    assert_eq!(r.below_min, 2);
    assert!(full(&r).contains("LOW: 2"));
    // todas bajas: refs de respaldo y low_confidence, nunca empty
    let v = vec![
        ranked(cand("b.rs", 1, 3), 0.2),
        ranked(cand("c.rs", 1, 3), 0.1),
    ];
    let r = build_context(&q, retrieved(v));
    assert_eq!(r.status, Status::Weak);
    assert_eq!(r.fragments.len(), 2);
    assert!(r.fragments.iter().all(|f| f.content.is_none()));
}

#[test]
fn score_gap_cut_is_reported_not_omitted() {
    let q = Query::new("x");
    let v = vec![
        ranked(cand("a.rs", 1, 3), 1.0),
        ranked(cand("b.rs", 1, 3), 0.95),
        ranked(cand("c.rs", 1, 3), 0.6),
        ranked(cand("d.rs", 1, 3), 0.55),
    ];
    let r = build_context(&q, retrieved(v));
    assert_eq!(r.fragments.len(), 2);
    assert_eq!(r.cut, Some(CutKind::ScoreGap));
    assert_eq!(r.cut_count, 2);
    assert_eq!(r.omitted_count, 0);
    assert!(full(&r).contains("LIMIT: none  CUT: score-gap"));
    assert!(render_json(&r).contains("\"cut\":\"score_gap\""));
    // al menos 1 resultado y sin corte si no hay salto
    let r = build_context(&q, many(1, 3));
    assert_eq!(r.fragments.len(), 1);
    assert_eq!(r.cut, None);
}

#[test]
fn contained_fragment_is_deduplicated() {
    let q = Query::new("x");
    let mut inner = cand("a.rs", 12, 3);
    inner.symbol = Some("inner".into());
    let v = vec![
        ranked(cand("a.rs", 10, 20), 0.95),
        ranked(inner, 0.94),
        ranked(cand("a.rs", 40, 3), 0.93),
    ];
    let r = build_context(&q, retrieved(v));
    let lines: Vec<[u32; 2]> = r.fragments.iter().map(|f| f.lines()).collect();
    assert_eq!(lines, vec![[10, 29], [40, 42]]);
    assert_eq!(r.omitted_count, 0);
}

#[test]
fn low_confidence_verdict_gives_refs_and_coverage() {
    let q = Query::new("zebra quantum");
    let v: Vec<Ranked> = (0..6)
        .map(|i| {
            let mut c = cand(&format!("f{i}.rs"), 1, 3);
            c.signature = Some(format!("fn f{i}()"));
            ranked(c, 0.3 - i as f32 * 0.01)
        })
        .collect();
    let mut rt = retrieved(v);
    rt.low_confidence = true;
    rt.terms = vec!["zebra".into(), "quantum".into()];
    let r = build_context(&q, rt);
    assert_eq!(r.status, Status::Weak);
    assert_eq!(r.fragments.len(), 4);
    assert!(r.fragments.iter().all(|f| f.content.is_none()));
    assert_eq!(r.below_min, 6);
    let out = full(&r);
    assert!(out.contains("LOW: 6"), "{out}");
    assert!(out.contains("sig: fn f0()"), "{out}");
    assert!(out.contains("COVERAGE: zebra ✗ · quantum ✗\n"), "{out}");
    assert!(estimate_tokens(&render_compact(&r)) <= 333);
}

/// Cuatro candidatos con `alpha` en el contenido de todos y `beta` solo en el último; el tope
/// de contenido de la vía deja el cuarto como ref (sin contenido) y fija el orden.
fn with_presence() -> Retrieved {
    let v = (0..4)
        .map(|i| {
            let mut c = cand(&format!("f{i}.rs"), 1, 1);
            c.content = if i == 3 {
                "alpha beta".into()
            } else {
                "alpha".into()
            };
            let mut r = ranked(c, 0.9 - i as f32 * 0.01);
            r.present = vec![true, i == 3, false];
            r
        })
        .collect();
    let mut rt = retrieved(v);
    rt.terms = vec!["alpha".into(), "beta".into(), "gamma".into()];
    rt.content_cap = Some(3);
    rt
}

#[test]
fn coverage_separates_visible_terms_from_terms_only_in_refs() {
    let r = build_context(&Query::new("alpha beta gamma"), with_presence());
    let got: Vec<(&str, usize, usize, usize)> = r
        .coverage
        .iter()
        .map(|c| (c.term.as_str(), c.visible, c.refs, c.candidates))
        .collect();
    // `beta` solo está en la ref: no se ve, así que no es ✓
    assert_eq!(
        got,
        vec![("alpha", 3, 1, 4), ("beta", 0, 1, 1), ("gamma", 0, 0, 0)]
    );
    let out = render_compact(&r);
    assert!(
        out.contains("COVERAGE: alpha ✓3+1ref · beta ref1 · gamma ✗\n"),
        "{out}"
    );
    let json = render_json(&r);
    assert!(
        json.contains(
            "\"coverage\":[{\"term\":\"alpha\",\"visible\":3,\"refs\":1,\"candidates\":4}"
        ),
        "{json}"
    );
}

#[test]
fn coverage_counts_a_term_cut_from_a_truncated_fragment_as_ref() {
    let mut q = Query::new("tail");
    q.limits.max_fragment_lines = 3;
    let mut c = cand("a.rs", 1, 10);
    c.content.push_str("\ntail");
    c.origin.set_lines([1, 11]);
    let mut r = ranked(c, 0.9);
    r.present = vec![true];
    let mut rt = retrieved(vec![r]);
    rt.terms = vec!["tail".into()];
    let r = build_context(&q, rt);
    assert!(r.fragments[0].truncated);
    assert_eq!((r.coverage[0].visible, r.coverage[0].refs), (0, 1));
}

/// Candidato de 60 líneas `filler {i}` con `needle` en las líneas 10 y 50 del contenido.
fn sparse_hits(start: u32) -> Ranked {
    let mut c = cand("a.rs", start, 60);
    c.content = (0..60)
        .map(|i| match i {
            10 | 50 => format!("let needle_{i} = {i};"),
            _ => format!("filler {i}"),
        })
        .collect::<Vec<_>>()
        .join("\n");
    c.matches = vec!["needle".into()];
    c.signature = Some("fn f()".into());
    ranked(c, 0.9)
}

#[test]
fn sparse_regex_hits_in_a_long_fragment_become_an_excerpt() {
    let mut rk = sparse_hits(101);
    rk.candidate.matches = vec!["needle".into()];
    let mut rt = retrieved(vec![rk]);
    rt.route = Route::Regex;
    let r = build_context(&Query::new("needle"), rt);
    let f = &r.fragments[0];
    assert_eq!(f.excerpts, Some(vec![[109, 113], [149, 153]]));
    assert!(f.truncated);
    assert_eq!(f.lines(), [101, 160]);
    let out = render_compact(&r);
    let expected = "sig: fn f()\n…\n109 filler 8\n110 filler 9\n111 let needle_10 = 10;\n112 filler 11\n113 filler 12\n…\n149 filler 48\n";
    assert!(out.contains(expected), "{out}");
    assert!(out.contains("153 filler 52\n…\n"), "{out}");
    assert!(render_json(&r).contains("\"excerpts\":[[109,113],[149,153]]"));
}

#[test]
fn text_hits_in_a_fragment_that_fits_keep_the_whole_fragment() {
    // un valor bajo su comentario no contiene los términos: con texto no se extracta
    let r = build_context(&Query::new("needle"), retrieved(vec![sparse_hits(1)]));
    assert!(r.fragments[0].excerpts.is_none());
    assert_eq!(r.fragments[0].content.as_ref().unwrap().lines().count(), 60);
}

#[test]
fn route_definitions_are_never_excerpted() {
    let mut rk = sparse_hits(1);
    rk.candidate.matches = vec!["needle".into()];
    let mut rt = retrieved(vec![rk]);
    rt.route = Route::Regex;
    rt.content_cap = Some(1);
    let r = build_context(&Query::new("needle"), rt);
    assert!(r.fragments[0].excerpts.is_none());
}

#[test]
fn short_or_dense_fragments_are_delivered_whole() {
    // corto: 10 líneas con una coincidencia
    let mut c = cand("a.rs", 1, 10);
    c.matches = vec!["value".into()];
    let r = build_context(&Query::new("value"), retrieved(vec![ranked(c, 0.9)]));
    assert!(r.fragments[0].excerpts.is_none());
    assert_eq!(r.fragments[0].content.as_ref().unwrap().lines().count(), 10);
    // largo pero denso: `value` está en todas las líneas
    let mut c = cand("b.rs", 1, 40);
    c.matches = vec!["value".into()];
    let r = build_context(&Query::new("value"), retrieved(vec![ranked(c, 0.9)]));
    assert!(r.fragments[0].excerpts.is_none());
}

#[test]
fn a_fragment_that_does_not_fit_keeps_its_hits_instead_of_its_head() {
    // 30 líneas, coincidencia al final: recortar por la cabeza la perdería
    let mut c = cand("a.rs", 1, 30);
    c.content = (0..30)
        .map(|i| {
            if i == 28 {
                "let needle = 1;".to_string()
            } else {
                format!("filler line number {i} with some padding")
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    c.matches = vec!["needle".into()];
    let mut q = Query::new("needle");
    q.limits.max_tokens = 150;
    let r = build_context(&q, retrieved(vec![ranked(c, 0.9)]));
    let f = &r.fragments[0];
    assert_eq!(f.excerpts, Some(vec![[27, 30]]));
    assert!(render_compact(&r).contains("29 let needle = 1;\n"));
}

#[test]
fn excerpt_keeps_the_spans_with_more_distinct_matches_when_not_all_fit() {
    // `alpha` en la línea 5; `alpha` y `beta` en la 45: solo cabe un tramo
    let mut c = cand("a.rs", 1, 60);
    c.content = (0..60)
        .map(|i| match i {
            5 => "alpha".to_string(),
            45 => "alpha beta".to_string(),
            _ => format!("filler line number {i} with padding to make it long"),
        })
        .collect::<Vec<_>>()
        .join("\n");
    c.matches = vec!["alpha".into(), "beta".into()];
    let mut q = Query::new("alpha beta");
    q.limits.max_tokens = 200;
    let r = build_context(&q, retrieved(vec![ranked(c, 0.9)]));
    assert_eq!(r.fragments[0].excerpts, Some(vec![[44, 48]]));
}

#[test]
fn regex_excerpts_match_the_found_text() {
    let mut rk = sparse_hits(1);
    rk.candidate.matches = vec!["needle_50".into()];
    let mut rt = retrieved(vec![rk]);
    rt.route = Route::Regex;
    let r = build_context(&Query::new("needle_50"), rt);
    assert_eq!(r.fragments[0].excerpts, Some(vec![[49, 53]]));
}

#[test]
fn weak_text_search_suggests_real_names_and_a_good_one_does_not() {
    let mut c = cand("a.dart", 1, 1);
    c.content = "static const maxDelay = Duration(minutes: 1);".into();
    let mut r = ranked(c, 0.3);
    r.present = vec![false, false];
    let mut rt = retrieved(vec![r.clone()]);
    rt.terms = vec!["save".into(), "delay".into()];
    rt.low_confidence = true;
    let weak = build_context(&Query::new("save delay"), rt);
    assert_eq!(weak.suggestions, ["maxDelay"]);
    assert!(render_compact(&weak).contains("\nTRY: maxDelay\n"));
    // `maxdelay` se ve en el contenido: búsqueda buena, sin `TRY`
    r.present = vec![true];
    let mut rt = retrieved(vec![r]);
    rt.terms = vec!["maxdelay".into()];
    let good = build_context(&Query::new("maxdelay"), rt);
    assert!(good.suggestions.is_empty());
    assert!(!render_compact(&good).contains("TRY:"));
}

#[test]
fn route_content_cap_leaves_the_rest_as_refs() {
    let q = Query::new("x");
    let mut rt = many(3, 5);
    rt.content_cap = Some(1);
    let r = build_context(&q, rt);
    let with_content: Vec<bool> = r.fragments.iter().map(|f| f.content.is_some()).collect();
    assert_eq!(with_content, vec![true, false, false]);
}

#[test]
fn route_token_cap_bounds_the_output() {
    let q = Query::new("x");
    let mut rt = many(3, 60);
    rt.token_cap = Some(167);
    let r = build_context(&q, rt);
    assert_eq!(r.chars.budget, chars_for(167));
    assert!(estimate_tokens(&render_compact(&r)) <= 167);
    // el tope nunca amplía el presupuesto del usuario
    let mut q = Query::new("x");
    q.limits.max_tokens = 83;
    let mut rt = many(1, 3);
    rt.token_cap = Some(500);
    assert_eq!(build_context(&q, rt).chars.budget, chars_for(83));
}

#[test]
fn candidates_never_yield_empty() {
    let mut q = Query::new("x");
    q.limits.min_score = Some(0.99);
    let r = build_context(&q, many(2, 3));
    assert_ne!(r.status, Status::Empty);
    assert_eq!(r.below_min, 2);
}

/// Candidato con símbolo, contenido propio y nombre de archivo.
fn named(path: &str, symbol: &str, content: &str, score: f32) -> Ranked {
    named_at(path, 1, symbol, content, score)
}

fn named_at(path: &str, start: u32, symbol: &str, content: &str, score: f32) -> Ranked {
    let mut c = cand(path, start, 3);
    c.symbol = Some(symbol.into());
    c.content = content.into();
    ranked(c, score)
}

#[test]
fn mmr_diversity_replaces_the_score_gap_cut() {
    let q = Query::new("x");
    let v = vec![
        named_at("a.rs", 1, "one", "rate limit check", 1.0),
        named_at("a.rs", 20, "two", "rate limit check", 0.95),
        named_at("b.rs", 1, "three", "session renew", 0.6),
    ];
    let r = build_context(&q, retrieved(v));
    // `three` está por debajo del 90 % del primero pero aporta una pieza distinta
    let symbols: Vec<&str> = r
        .fragments
        .iter()
        .map(|f| f.symbol.as_deref().unwrap())
        .collect();
    assert_eq!(symbols, ["one", "three", "two"]);
    assert_eq!(r.cut, None);
}

#[test]
fn route_definitions_stay_first_and_are_not_reordered() {
    let q = Query::new("x");
    let v = vec![
        named("a.rs", "exact", "same words", 1.0),
        named("a.rs", "dup", "same words", 0.9),
        named("b.rs", "other", "different text", 0.85),
    ];
    let mut rt = retrieved(v);
    rt.content_cap = Some(1);
    let r = build_context(&q, rt);
    assert_eq!(r.fragments[0].symbol.as_deref(), Some("exact"));
    assert_eq!(r.fragments[1].symbol.as_deref(), Some("other"));
}

/// `regular` resultados sueltos y la familia `Share`: `Update` (pasa `min_score`)
/// y `Stop`, `Start` (entran solo por la familia).
/// Contenedor de 60 líneas con tres miembros; el candidato trae solo `content_lines`.
fn container(content_lines: u32) -> Ranked {
    let mut c = cand("src/poller.rs", 1, content_lines);
    c.symbol = Some("Poller".into());
    c.kind = Some("impl".into());
    c.signature = Some("impl Poller".into());
    c.members = ["start", "stop", "poll"]
        .iter()
        .enumerate()
        .map(|(i, n)| Member {
            symbol: format!("Poller::{n}"),
            signature: format!("fn {n}()"),
            lines: [2 + 20 * i as u32, 20 + 20 * i as u32],
        })
        .collect();
    ranked(c, 0.9)
}

#[test]
fn container_whose_body_is_cut_is_delivered_as_a_schema() {
    let r = build_context(&Query::new("x"), retrieved(vec![container(10)]));
    let f = &r.fragments[0];
    assert!(f.content.is_none() && !f.truncated);
    let members = f.schema.as_ref().unwrap();
    assert_eq!(members.len(), 3);
    assert_eq!(members[2].lines, [42, 60]);
    let out = render_compact(&r);
    let schema =
        "sig: impl Poller\nmembers:\n  2-20 fn start()\n  22-40 fn stop()\n  42-60 fn poll()\n";
    assert!(out.contains(schema), "{out}");
}

#[test]
fn container_that_fits_keeps_its_body() {
    let r = build_context(&Query::new("x"), retrieved(vec![container(60)]));
    let f = &r.fragments[0];
    assert!(f.schema.is_none());
    assert!(f.content.is_some());
}

#[test]
fn schema_members_link_to_the_delivered_fragments_that_are_them() {
    let mut poll = cand("src/poller.rs", 42, 19);
    poll.symbol = Some("Poller::poll".into());
    let rt = retrieved(vec![container(10), ranked(poll, 0.88)]);
    let r = build_context(&Query::new("x"), rt);
    let links: Vec<Option<usize>> = r.fragments[0]
        .schema
        .iter()
        .flatten()
        .map(|m| m.fragment)
        .collect();
    assert_eq!(links, [None, None, Some(2)]);
    assert!(render_compact(&r).contains("  42-60 fn poll() [2]\n"));
}

#[test]
fn schema_is_trimmed_to_the_members_that_fit() {
    let mut q = Query::new("x");
    q.limits.max_tokens = 60;
    let r = build_context(&q, retrieved(vec![container(10)]));
    let f = &r.fragments[0];
    assert!(f.truncated);
    assert!(f.schema.as_ref().unwrap().len() < 3);
    assert!(estimate_tokens(&render_compact(&r)) <= 70);
}
