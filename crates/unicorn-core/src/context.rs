//! Constructor de contexto: `Vec<Ranked> + límites -> Response`.
use std::collections::HashSet;

use crate::container::{body_is_cut, link_members, schema_fragment};
use crate::mmr;
use crate::model::*;
use crate::render::{render_compact, render_fragment};
use crate::symbol::{identifiers, short_name};
use crate::tokenize::unique_tokens;
use crate::tokens::estimate_tokens;

const MAX_OMITTED_REFS: usize = 5;
/// Mínimo de líneas que deben caber al recortar por presupuesto.
const MIN_TRIMMED_LINES: usize = 3;
/// Refs de respaldo cuando todo queda por debajo de `min_score`.
const FALLBACK_REFS: usize = 4;
/// Corte adaptativo: un resultado con `score < CUT_RATIO * score[0]` y los siguientes se cortan
/// (solo si MMR no añadió diversidad).
const CUT_RATIO: f32 = 0.9;
/// Máximo de `refs:[n]` por fragmento.
const MAX_REFS: usize = 3;
/// Longitud mínima del nombre corto para enlazar fragmentos.
const MIN_REF_NAME: usize = 3;
/// MMR elige cada hueco entre este múltiplo de `max_fragments` candidatos: más allá
/// ya no entrarían y el coste de comparar crece al cuadrado.
const MMR_POOL_FACTOR: usize = 3;

/// Presupuesto de tokens efectivo: el del usuario, acotado por el tope de la vía.
fn token_budget(q: &Query, r: &Retrieved) -> usize {
    r.token_cap
        .map_or(q.limits.max_tokens, |cap| cap.min(q.limits.max_tokens))
}

/// Qué candidatos se consideran y en qué orden; no depende del presupuesto de salida.
struct Plan {
    /// Índices de `ranked` que superan `min_score`, en orden de entrega, seguidos de los
    /// que entran solo por su familia (refs que no cuentan para `max_fragments` ni `max_files`).
    order: Vec<usize>,
    /// Índices de `ranked` bajo `min_score`.
    below: Vec<usize>,
    /// MMR cambió el orden: la diversidad sustituye al corte por salto de score.
    diversified: bool,
    /// Por candidato de `ranked`: es miembro de una familia entregable.
    in_family: Vec<bool>,
}

fn is_eligible(q: &Query, rk: &Ranked) -> bool {
    rk.via_family || q.limits.min_score.is_none_or(|min| rk.score >= min)
}

/// Familia (posición en `Retrieved::families`) a la que pertenece el candidato.
fn family_of(r: &Retrieved, c: &Candidate) -> Option<usize> {
    r.families.iter().position(|f| {
        f.members
            .iter()
            .any(|m| m.path == c.origin.path() && m.line == c.start_line())
    })
}

fn mmr_item(r: &Retrieved, i: usize) -> mmr::Item<'_> {
    let rk = &r.ranked[i];
    mmr::Item {
        relevance: rk.score,
        file: rk.candidate.origin.path(),
        tokens: unique_tokens(&rk.candidate.content).into_iter().collect(),
        family: family_of(r, &rk.candidate),
    }
}

fn plan(q: &Query, r: &Retrieved) -> Plan {
    let (eligible, below): (Vec<usize>, Vec<usize>) =
        (0..r.ranked.len()).partition(|&i| is_eligible(q, &r.ranked[i]));
    let (family_refs, order): (Vec<usize>, Vec<usize>) =
        eligible.into_iter().partition(|&i| r.ranked[i].via_family);
    // las definiciones que impone la vía van primero y no se reordenan
    let fixed = order
        .iter()
        .take_while(|&&i| i < r.content_cap.unwrap_or(0))
        .count();
    let window = (fixed + MMR_POOL_FACTOR * q.limits.max_fragments).min(order.len());
    let pool = &order[fixed..window];
    let items: Vec<mmr::Item> = pool.iter().map(|&i| mmr_item(r, i)).collect();
    let reordered: Vec<usize> = mmr::reorder(&items).into_iter().map(|k| pool[k]).collect();
    let diversified = reordered != pool;
    let order = [&order[..fixed], &reordered, &order[window..], &family_refs].concat();
    Plan {
        order,
        below,
        diversified,
        in_family: r
            .ranked
            .iter()
            .map(|rk| family_of(r, &rk.candidate).is_some())
            .collect(),
    }
}

pub fn build_context(q: &Query, r: Retrieved) -> Response {
    let l = &q.limits;
    let tok_chars = token_budget(q, &r).saturating_mul(4);
    // Presupuesto duro en caracteres: el más restrictivo de ambos.
    let (budget, label) = match l.max_chars {
        Some(c) if c < tok_chars => (c, LimitKind::Chars),
        _ => (tok_chars, LimitKind::Tokens),
    };

    // La cabecera global y la línea OMITTED también cuentan: se reserva su
    // tamaño iterando hasta que el render completo cabe.
    let plan = plan(q, &r);
    let mut reserve = 0usize;
    let mut resp = assemble(q, &r, &plan, 0, label);
    for _ in 0..64 {
        resp = assemble(q, &r, &plan, budget.saturating_sub(reserve), label);
        // dos pasadas: el número de tokens usados forma parte del render
        resp.tokens.used = estimate_tokens(&render_compact(&resp));
        resp.tokens.used = estimate_tokens(&render_compact(&resp));
        let len = render_compact(&resp).chars().count();
        if len <= budget {
            return resp;
        }
        reserve += len - budget;
    }
    resp.warnings
        .push("presupuesto demasiado pequeño para la cabecera".into());
    resp
}

/// Nombre corto del símbolo (`Clase.metodo` -> `metodo`); sin él en secciones Markdown.
fn fragment_short_name(f: &Fragment) -> Option<&str> {
    if f.kind.as_deref() == Some("section") {
        return None;
    }
    let name = short_name(f.symbol.as_deref()?);
    (name.chars().count() >= MIN_REF_NAME).then_some(name)
}

/// `refs`: el contenido de un fragmento menciona el símbolo de otro entregado.
fn link_refs(frags: &mut [Fragment]) {
    let idents: Vec<HashSet<&str>> = frags
        .iter()
        .map(|f| f.content.as_deref().map(identifiers).unwrap_or_default())
        .collect();
    let refs: Vec<Vec<usize>> = (0..frags.len())
        .map(|i| {
            let me = fragment_short_name(&frags[i]);
            (0..frags.len())
                .filter(|&j| j != i)
                .filter(|&j| {
                    let Some(n) = fragment_short_name(&frags[j]) else {
                        return false;
                    };
                    Some(n) != me && frags[j].symbol != frags[i].symbol && idents[i].contains(n)
                })
                .map(|j| j + 1)
                .take(MAX_REFS)
                .collect()
        })
        .collect();
    for (f, r) in frags.iter_mut().zip(refs) {
        f.refs = r;
    }
}

/// Origen del fragmento: el del candidato, con el rango local recortado hasta `end`.
fn with_end_line(origin: &Origin, end: u32) -> Origin {
    let mut origin = origin.clone();
    if let Some([start, _]) = origin.lines() {
        origin.set_lines([start, end.max(start)]);
    }
    origin
}

/// Fragmento de salida para un candidato puntuado.
fn make_fragment(
    rk: &Ranked,
    end: u32,
    content: Option<String>,
    truncated: bool,
    show_sig: bool,
) -> Fragment {
    let c = &rk.candidate;
    Fragment {
        origin: with_end_line(&c.origin, end),
        symbol: c.symbol.clone(),
        kind: c.kind.clone(),
        score: (rk.score * 100.0).round() / 100.0,
        relevance: rk.relevance,
        matches: c.matches.clone(),
        truncated,
        content,
        signature: c.signature.clone(),
        refs: vec![],
        name_match: c.name_match,
        show_sig,
        schema: None,
    }
}

/// Coste en caracteres de entregar el candidato solo como ref.
fn ref_cost(rk: &Ranked) -> usize {
    let c = &rk.candidate;
    let f = make_fragment(rk, c.end_line(), None, false, c.signature.is_some());
    render_fragment(1, &f).chars().count()
}

/// Espacio de los miembros de familia: no cuentan para `max_fragments` ni `max_files` (son
/// refs baratas que completan el flujo) y su coste se reserva, para que el contenido de
/// los primeros resultados no lo agote.
struct FamilySpace {
    /// Caracteres que aún deben quedar libres para los miembros por entregar.
    pending: usize,
    /// Miembros ya entregados.
    delivered: usize,
}

impl FamilySpace {
    fn new(r: &Retrieved, plan: &Plan) -> Self {
        let pending = plan
            .order
            .iter()
            .filter(|&&i| plan.in_family[i])
            .map(|&i| ref_cost(&r.ranked[i]))
            .sum();
        FamilySpace {
            pending,
            delivered: 0,
        }
    }

    /// Espacio que `rk` deja a los demás miembros. Las refs que solo entran por la familia
    /// ya son esa reserva; un miembro regular deja la de los otros, no la suya.
    fn reserved_from(&self, rk: &Ranked, member: bool) -> usize {
        match (rk.via_family, member) {
            (true, _) => 0,
            (false, true) => self.pending.saturating_sub(ref_cost(rk)),
            (false, false) => self.pending,
        }
    }

    fn record(&mut self, cost: usize) {
        self.pending = self.pending.saturating_sub(cost);
        self.delivered += 1;
    }
}

/// Ubicaciones `path:a-b Símbolo` de los candidatos aún sin resolver.
fn omitted_refs(ranked: &[Ranked], settled: &[bool]) -> Vec<String> {
    ranked
        .iter()
        .zip(settled)
        .filter(|(_, done)| !**done)
        .map(|(rk, _)| {
            let c = &rk.candidate;
            let mut s = c.origin.reference().to_string();
            if let Some(sym) = &c.symbol {
                s.push(' ');
                s.push_str(sym);
            }
            s
        })
        .collect()
}

/// Por término: en cuántos fragmentos entregados y en cuántos candidatos aparece.
fn term_coverage(
    terms: &[String],
    candidates: &[Ranked],
    delivered: &[&Ranked],
) -> Vec<TermCoverage> {
    let all: Vec<&Ranked> = candidates.iter().collect();
    let containing = |rows: &[&Ranked], i: usize| {
        rows.iter()
            .filter(|r| r.present.get(i) == Some(&true))
            .count()
    };
    terms
        .iter()
        .enumerate()
        .map(|(i, term)| TermCoverage {
            term: term.clone(),
            delivered: containing(delivered, i),
            candidates: containing(&all, i),
        })
        .collect()
}

/// Familias con al menos dos miembros entre los fragmentos entregados.
fn family_lines(families: &[Family], frags: &[Fragment]) -> Vec<FamilyLine> {
    families
        .iter()
        .filter_map(|family| {
            let members: Vec<FamilyRef> = family
                .members
                .iter()
                .filter_map(|m| {
                    let at = frags
                        .iter()
                        .position(|f| f.origin.path() == m.path && f.lines()[0] == m.line)?;
                    Some(FamilyRef {
                        label: m.label.clone(),
                        fragment: at + 1,
                        content: frags[at].content.is_some(),
                    })
                })
                .collect();
            (members.len() >= 2).then(|| FamilyLine {
                root: family.root.clone(),
                directory: families
                    .iter()
                    .any(|other| !std::ptr::eq(other, family) && other.root == family.root)
                    .then(|| {
                        let path = frags[members[0].fragment - 1].origin.path();
                        path.rsplit_once('/').map_or(".", |(dir, _)| dir).to_owned()
                    }),
                members,
            })
        })
        .collect()
}

/// Hueco de un fragmento: su número, el espacio que queda y si lleva contenido.
struct Slot {
    number: usize,
    remaining: usize,
    max_lines: usize,
    no_content: bool,
}

/// Fragmento de `rk` que cabe en `slot` y su coste en caracteres: con el contenido
/// recortado por líneas o, si es un contenedor cuyo cuerpo no cabe, con su esquema.
fn fit_fragment(rk: &Ranked, slot: &Slot) -> Option<(Fragment, usize)> {
    let c = &rk.candidate;
    let all: Vec<&str> = if slot.no_content {
        Vec::new()
    } else {
        c.content.lines().collect()
    };
    let orig_total = all.len();
    let lines = &all[..orig_total.min(slot.max_lines)];
    let total = lines.len();
    let fitting = |f: Fragment| {
        let cost = render_fragment(slot.number, &f).chars().count();
        (cost <= slot.remaining).then_some((f, cost))
    };
    let schema = || {
        let base = || make_fragment(rk, c.end_line(), None, false, false);
        (1..=c.members.len())
            .rev()
            .find_map(|keep| fitting(schema_fragment(base(), c, keep)))
    };
    let wants_schema = !slot.no_content && !c.members.is_empty();
    if wants_schema
        && body_is_cut(c)
        && let Some(hit) = schema()
    {
        return Some(hit);
    }
    let trimmed = (0..=total).rev().find_map(|k| {
        // recortar por presupuesto exige que quepan al menos 3 líneas
        if k < total && k < MIN_TRIMMED_LINES {
            return None;
        }
        let cut = k < orig_total;
        let end = if cut {
            c.start_line() + k.saturating_sub(1) as u32
        } else {
            c.end_line()
        };
        let show_sig = c.signature.is_some() && (k == 0 || c.decl_line < c.start_line());
        let content = (k > 0).then(|| lines[..k].join("\n"));
        fitting(make_fragment(rk, end, content, cut, show_sig))
    });
    trimmed.or_else(|| wants_schema.then(schema).flatten())
}

fn assemble(q: &Query, r: &Retrieved, plan: &Plan, avail: usize, label: LimitKind) -> Response {
    let l = &q.limits;
    let mut frags: Vec<Fragment> = Vec::new();
    let mut files: HashSet<&str> = HashSet::new();
    let mut used = 0usize;
    let mut limit: Option<LimitKind> = None;
    let mut skipped_files = false;
    let mut cut: Option<CutKind> = None;
    let mut cut_count = 0usize;
    // el corte adaptativo mide contra el mejor resultado de texto, no contra las definiciones de la vía
    let top = r
        .ranked
        .get(r.content_cap.unwrap_or(0))
        .or(r.ranked.first())
        .map_or(0.0, |x| x.score);
    // rangos entregados por archivo, para descartar fragmentos contenidos en otro
    let mut delivered: Vec<(&str, u32, u32)> = Vec::new();
    let mut delivered_ranked: Vec<&Ranked> = Vec::new();
    // true = entregado, descartado o fusionado (no cuenta como omitido)
    let mut settled = vec![false; r.ranked.len()];
    for &i in &plan.below {
        settled[i] = true;
    }
    let mut family = FamilySpace::new(r, plan);

    for &i in &plan.order {
        let rk = &r.ranked[i];
        let c = &rk.candidate;
        let member = plan.in_family[i];
        // 1. corte adaptativo: salto de score respecto al primero (sin diversidad MMR)
        if !plan.diversified && !member && top > 0.0 && rk.score < CUT_RATIO * top {
            settled[i] = true;
            cut = Some(CutKind::ScoreGap);
            cut_count += 1;
            continue;
        }
        // 1b. contenido en otro fragmento ya entregado del mismo archivo (solo lo local tiene rangos)
        if c.origin.lines().is_some()
            && delivered.iter().any(|(p, a, b)| {
                *p == c.origin.path() && *a <= c.start_line() && c.end_line() <= *b
            })
        {
            settled[i] = true;
            continue;
        }
        // 2. límite de fragmentos (los miembros de familia no cuentan)
        if !member && frags.len() - family.delivered >= l.max_fragments {
            limit = Some(LimitKind::Fragments);
            if family.pending > 0 {
                continue;
            }
            break;
        }
        let is_new = !files.contains(c.origin.path());
        // 6. full: el archivo se entrega una sola vez
        if !is_new && l.detail == Detail::Full {
            settled[i] = true;
            continue;
        }
        // 3. archivo nuevo con el cupo lleno: omitir y seguir
        if is_new && !member && files.len() >= l.max_files {
            skipped_files = true;
            continue;
        }

        // 4. refs sin contenido: detail=refs, tope de la vía, resto tras el top o miembro solo de familia
        let no_content = l.detail == Detail::Refs
            || rk.via_family
            || r.content_cap.is_some_and(|cap| frags.len() >= cap)
            || (l.detail == Detail::Auto && frags.len() >= AUTO_CONTENT);
        // 5. coste de cabecera + contenido; recortar líneas o dar el esquema hasta caber
        let slot = Slot {
            number: frags.len() + 1,
            remaining: avail.saturating_sub(used + family.reserved_from(rk, member)),
            max_lines: l.max_fragment_lines,
            no_content,
        };
        let fitted = fit_fragment(rk, &slot).or_else(|| {
            (member && !no_content)
                .then(|| {
                    fit_fragment(
                        rk,
                        &Slot {
                            no_content: true,
                            ..slot
                        },
                    )
                })
                .flatten()
        });
        match fitted {
            Some((f, cost)) => {
                used += cost;
                if member {
                    family.record(ref_cost(rk));
                }
                files.insert(c.origin.path());
                settled[i] = true;
                delivered.push((c.origin.path(), f.lines()[0], f.lines()[1]));
                delivered_ranked.push(rk);
                frags.push(f);
            }
            // sin espacio: los siguientes siguen su turno si aún hay refs de familia por reservar
            None if family.pending > 0 && !rk.via_family => {
                limit = Some(label);
            }
            None => {
                limit = Some(label);
                break;
            }
        }
    }
    // todo quedó bajo el umbral: entregar refs de respaldo (nunca un vacío silencioso)
    let mut fallback = false;
    if frags.is_empty() && limit.is_none() {
        for rk in plan.below.iter().take(FALLBACK_REFS).map(|&i| &r.ranked[i]) {
            let c = &rk.candidate;
            let f = make_fragment(rk, c.end_line(), None, false, c.signature.is_some());
            let cost = render_fragment(frags.len() + 1, &f).chars().count();
            if used + cost > avail {
                break;
            }
            used += cost;
            files.insert(c.origin.path());
            delivered_ranked.push(rk);
            frags.push(f);
            fallback = true;
        }
    }
    if limit.is_none() && skipped_files {
        limit = Some(LimitKind::Files);
    }
    link_refs(&mut frags);
    link_members(&mut frags);
    let families = family_lines(&r.families, &frags);

    let omitted_all = omitted_refs(&r.ranked, &settled);
    let omitted_count = omitted_all.len();

    let distinct: HashSet<&str> = r.ranked.iter().map(|x| x.candidate.origin.path()).collect();
    let any_truncated = frags.iter().any(|f| f.truncated);
    // nunca un `empty` si hubo candidatos
    let status = if r.ranked.is_empty() {
        Status::Empty
    } else if r.low_confidence || fallback || frags.is_empty() {
        Status::LowConfidence
    } else if limit.is_some() || any_truncated {
        Status::Truncated
    } else {
        Status::Ok
    };

    Response {
        schema_version: 2,
        sources: r.sources.clone(),
        query: q.text.clone(),
        status,
        files: Count {
            delivered: files.len(),
            found: r.files_found.max(distinct.len()),
        },
        fragments_count: Count {
            delivered: frags.len(),
            found: r.ranked.len(),
        },
        tokens: TokenUsage {
            used: 0,
            budget: token_budget(q, r),
        },
        limit,
        fragments: frags,
        omitted: omitted_all.into_iter().take(MAX_OMITTED_REFS).collect(),
        omitted_count,
        below_min: plan.below.len(),
        cut,
        cut_count,
        route: r.route,
        coverage: term_coverage(&r.terms, &r.ranked, &delivered_ranked),
        expanded: r.expanded.clone(),
        families,
        warnings: r.warnings.clone(),
        stale: r.stale,
        offset: q.offset,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::{render_compact, render_json};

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
    fn ranked(c: Candidate, score: f32) -> Ranked {
        Ranked {
            candidate: c,
            score,
            relevance: Relevance::from_score(score),
            present: vec![],
            via_family: false,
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
            families: vec![],
            warnings: vec![],
            stale: 0,
            sources: vec![],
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
        assert_eq!(r.schema_version, 2);
        assert!(render_json(&r).contains("\"status\":\"empty\""));
    }

    #[test]
    fn token_budget_30x50() {
        let mut q = Query::new("x");
        q.limits.max_tokens = 1000;
        q.limits.max_files = 100;
        q.limits.max_fragments = 100;
        let r = build_context(&q, many(30, 50));
        let out = render_compact(&r);
        assert!(estimate_tokens(&out) <= 1000, "{}", estimate_tokens(&out));
        assert_eq!(r.limit, Some(LimitKind::Tokens));
        assert_eq!(r.status, Status::Truncated);
        assert!(!r.fragments.is_empty());
        assert_eq!(r.omitted_count, 30 - r.fragments.len());
        assert_eq!(r.omitted.len(), 5);
        assert!(out.contains(&format!("(+{})", r.omitted_count - 5)));
        assert_eq!(r.tokens.used, estimate_tokens(&out));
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
        assert_eq!(build_context(&q, rt).status, Status::LowConfidence);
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
        let out = render_compact(&r);
        // líneas numeradas; sin `sig:` porque el contenido ya empieza por la declaración
        let expected = format!(
            "QUERY: opacity\nSTATUS: ok  ROUTE: text\nFILES: 1/1  FRAGMENTS: 1/1  TOKENS: ~{}/1500  LIMIT: none\n\
             [1] a/layer.rs:45-46 Layer.set_opacity (method) high [opacity,layer]\n\
             45 fn set_opacity() {{\n46 }}\n",
            estimate_tokens(&out)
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
        assert!(out.contains("\nsig: fn f(a: u32)\n"), "{out}");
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
        assert!(render_compact(&r).contains("LOW: 2"));
        // todas bajas: refs de respaldo y low_confidence, nunca empty
        let v = vec![
            ranked(cand("b.rs", 1, 3), 0.2),
            ranked(cand("c.rs", 1, 3), 0.1),
        ];
        let r = build_context(&q, retrieved(v));
        assert_eq!(r.status, Status::LowConfidence);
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
        assert!(render_compact(&r).contains("LIMIT: none  CUT: score-gap"));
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
        assert_eq!(r.status, Status::LowConfidence);
        assert_eq!(r.fragments.len(), 4);
        assert!(r.fragments.iter().all(|f| f.content.is_none()));
        assert_eq!(r.below_min, 6);
        let out = render_compact(&r);
        assert!(out.contains("LOW: 6"), "{out}");
        assert!(out.contains("sig: fn f0()"), "{out}");
        assert!(out.contains("COVERAGE: zebra ✗ · quantum ✗\n"), "{out}");
        assert!(estimate_tokens(&out) <= 200, "{}", estimate_tokens(&out));
    }

    /// Candidatos con `present` por término: `a` en todos, `b` solo en el último, `c` en ninguno.
    fn with_presence(n: usize) -> Retrieved {
        let v = (0..n)
            .map(|i| {
                let mut r = ranked(cand(&format!("f{i}.rs"), 1, 3), 0.9 - i as f32 * 0.01);
                r.present = vec![true, i == n - 1, false];
                r
            })
            .collect();
        let mut rt = retrieved(v);
        rt.terms = vec!["a".into(), "b".into(), "c".into()];
        rt
    }

    #[test]
    fn coverage_counts_delivered_and_candidate_fragments_per_term() {
        let mut q = Query::new("a b c");
        q.limits.max_fragments = 2;
        let r = build_context(&q, with_presence(4));
        let got: Vec<(&str, usize, usize)> = r
            .coverage
            .iter()
            .map(|c| (c.term.as_str(), c.delivered, c.candidates))
            .collect();
        // `b` está en un candidato que no se entregó: ✗ aunque exista
        assert_eq!(got, vec![("a", 2, 4), ("b", 0, 1), ("c", 0, 0)]);
        let out = render_compact(&r);
        assert!(out.contains("COVERAGE: a ✓2 · b ✗ · c ✗\n"), "{out}");
        let json = render_json(&r);
        assert!(
            json.contains("\"coverage\":[{\"term\":\"a\",\"delivered\":2,\"candidates\":4}"),
            "{json}"
        );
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
        rt.token_cap = Some(100);
        let r = build_context(&q, rt);
        assert_eq!(r.tokens.budget, 100);
        assert!(estimate_tokens(&render_compact(&r)) <= 100);
        // el tope nunca amplía el presupuesto del usuario
        let mut q = Query::new("x");
        q.limits.max_tokens = 50;
        let mut rt = many(1, 3);
        rt.token_cap = Some(300);
        assert_eq!(build_context(&q, rt).tokens.budget, 50);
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
    fn family_retrieved(regular: usize) -> Retrieved {
        let mut v: Vec<Ranked> = (0..regular)
            .map(|i| named(&format!("r{i}.rs"), &format!("regular{i}"), "text", 0.9))
            .collect();
        let members = [
            ("UpdateShare", 0.7, false),
            ("StopShare", 0.2, true),
            ("StartShare", 0.1, true),
        ];
        for (name, score, via_family) in members {
            let mut r = named(&format!("svc/{name}.cs"), name, "body", score);
            r.via_family = via_family;
            v.push(r);
        }
        let mut rt = retrieved(v);
        rt.families = vec![Family {
            root: "Share".into(),
            members: members
                .iter()
                .map(|(n, _, _)| FamilyMember {
                    label: n.trim_end_matches("Share").into(),
                    path: format!("svc/{n}.cs"),
                    line: 1,
                })
                .collect(),
        }];
        rt
    }

    #[test]
    fn family_members_below_min_score_are_delivered_as_refs() {
        let r = build_context(&Query::new("x"), family_retrieved(0));
        assert_eq!(r.below_min, 0);
        let content: Vec<bool> = r.fragments.iter().map(|f| f.content.is_some()).collect();
        assert_eq!(content, [true, false, false]);
        let refs: Vec<(&str, usize, bool)> = r.families[0]
            .members
            .iter()
            .map(|m| (m.label.as_str(), m.fragment, m.content))
            .collect();
        assert_eq!(
            refs,
            [("Update", 1, true), ("Stop", 2, false), ("Start", 3, false)]
        );
        let out = render_compact(&r);
        assert!(
            out.contains("FAMILY: Share → Update[1] ✓ Stop[2](ref) Start[3](ref)\n"),
            "{out}"
        );
        assert!(render_json(&r).contains("\"families\":[{\"root\":\"Share\""));
    }

    #[test]
    fn family_refs_do_not_count_against_max_fragments_or_files() {
        let mut q = Query::new("x");
        q.limits.max_fragments = 2;
        q.limits.max_files = 2;
        let r = build_context(&q, family_retrieved(3));
        // 2 resultados sueltos (el tope) y los 3 miembros de la familia, que no cuentan
        let regular = r
            .fragments
            .iter()
            .filter(|f| f.origin.path().starts_with('r'))
            .count();
        assert_eq!(regular, 2);
        assert_eq!(r.fragments.len(), 5);
        assert_eq!(r.limit, Some(LimitKind::Fragments));
        assert_eq!(r.families[0].members.len(), 3);
    }

    #[test]
    fn family_refs_keep_their_space_when_content_would_use_it_all() {
        let mut q = Query::new("x");
        q.limits.max_tokens = 200;
        let mut rt = family_retrieved(0);
        let long: Vec<String> = (0..200).map(|i| format!("line number {i}")).collect();
        rt.ranked[0].candidate.content = long.join("\n");
        let start = rt.ranked[0].candidate.start_line();
        rt.ranked[0].candidate.origin.set_lines([start, 200]);
        let r = build_context(&q, rt);
        assert_eq!(r.fragments.len(), 3, "{}", render_compact(&r));
        assert!(r.fragments[0].truncated);
        assert!(estimate_tokens(&render_compact(&r)) <= 200);
    }

    #[test]
    fn family_member_with_an_oversized_line_still_gets_a_reference() {
        let mut q = Query::new("x");
        q.limits.max_tokens = 200;
        let mut rt = family_retrieved(0);
        rt.ranked[0].candidate.content = "x".repeat(4_000);
        let response = build_context(&q, rt);
        assert_eq!(response.families[0].members.len(), 3);
        assert!(response.fragments[0].content.is_none());
        assert!(estimate_tokens(&render_compact(&response)) <= 200);
    }

    #[test]
    fn score_gap_cut_never_drops_family_refs() {
        let mut rt = family_retrieved(0);
        rt.ranked[0].score = 1.0;
        let r = build_context(&Query::new("x"), rt);
        assert_eq!(r.fragments.len(), 3);
        assert_eq!(r.cut, None);
    }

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
        q.limits.max_tokens = 54;
        let r = build_context(&q, retrieved(vec![container(10)]));
        let f = &r.fragments[0];
        assert!(f.truncated);
        assert!(f.schema.as_ref().unwrap().len() < 3);
        assert!(estimate_tokens(&render_compact(&r)) <= 54);
    }
}
