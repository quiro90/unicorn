//! Constructor de contexto: `Vec<Ranked> + límites -> Response`.
use std::collections::HashSet;

use crate::container::{body_is_cut, link_members, schema_fragment};
use crate::mmr;
use crate::model::*;
use crate::render::{render_compact, render_fragment};
use crate::suggest::suggestions;
use crate::symbol::{identifiers, short_name};
use crate::tokenize::unique_tokens;
use crate::tokens::chars_for;

const MAX_OMITTED_REFS: usize = 5;
/// Mínimo de líneas que deben caber al recortar por presupuesto.
const MIN_TRIMMED_LINES: usize = 3;
/// Extractos: solo en fragmentos de más de estas líneas; los cortos van enteros.
const EXCERPT_MIN_LINES: usize = 20;
/// Líneas de contexto a cada lado de una coincidencia.
const EXCERPT_CONTEXT: usize = 2;
/// Con regex, un extracto reemplaza al fragmento entero si sus líneas son a lo sumo 1/N del total.
const EXCERPT_SPARSE: usize = 3;
/// Refs de respaldo cuando todo queda por debajo de `min_score`.
const FALLBACK_REFS: usize = 4;
/// Corte adaptativo: un resultado con `score < CUT_RATIO * score[0]` y los siguientes se cortan
/// (solo si MMR no añadió diversidad).
const CUT_RATIO: f32 = 0.9;
/// El mismo corte al ubicar: cada resultado es una línea, así que se dejan más alternativas
/// (un solo resultado le quita al agente dónde mirar si el primero no era).
const LOCATE_CUT_RATIO: f32 = 0.7;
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
    let tok_chars = chars_for(token_budget(q, &r));
    // Presupuesto duro en caracteres: el del usuario, acotado por el tope de la vía.
    let budget = l.max_chars.map_or(tok_chars, |c| c.min(tok_chars));
    let label = LimitKind::Chars;

    // La cabecera global y la línea OMITTED también cuentan: se reserva su
    // tamaño iterando hasta que el render completo cabe.
    let plan = plan(q, &r);
    let mut reserve = 0usize;
    let mut resp = assemble(q, &r, &plan, 0, label);
    for _ in 0..64 {
        resp = assemble(q, &r, &plan, budget.saturating_sub(reserve), label);
        resp.chars.budget = budget;
        // dos pasadas: el número de caracteres usados forma parte del render
        resp.chars.used = render_compact(&resp).chars().count();
        resp.chars.used = render_compact(&resp).chars().count();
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
        excerpts: None,
        hits: vec![],
    }
}

/// Líneas del candidato que coinciden con la consulta (a lo sumo `max`), recortadas a
/// `HIT_CHARS` y sin la sangría.
fn hit_lines(rk: &Ranked, regex: bool, max: usize) -> Vec<Hit> {
    let c = &rk.candidate;
    let Some([start, _]) = c.origin.lines() else {
        return Vec::new();
    };
    // las líneas con más términos distintos de la consulta; a igualdad, las primeras
    let lines: Vec<&str> = c.content.lines().collect();
    let mut scored: Vec<(usize, usize)> = lines
        .iter()
        .enumerate()
        .map(|(i, line)| (i, line_matches(c, line, regex).len()))
        .filter(|&(_, n)| n > 0)
        .collect();
    scored.sort_by_key(|&(i, n)| (std::cmp::Reverse(n), i));
    scored.truncate(max);
    scored.sort_unstable();
    scored
        .into_iter()
        .map(|(i, _)| (i, lines[i]))
        .map(|(i, line)| {
            let line = line.trim();
            let text = match line.char_indices().nth(HIT_CHARS) {
                Some((cut, _)) => format!("{}…", &line[..cut]),
                None => line.to_owned(),
            };
            Hit {
                line: start + i as u32,
                text,
            }
        })
        .collect()
}

/// Suma a un resultado sin contenido sus líneas coincidentes, tantas como quepan en el hueco.
fn with_hits(rk: &Ranked, f: Fragment, cost: usize, slot: &Slot) -> (Fragment, usize) {
    let hits = hit_lines(rk, slot.regex, LOCATE_HITS);
    for keep in (1..=hits.len()).rev() {
        let mut g = f.clone();
        g.hits = hits[..keep].to_vec();
        // las líneas coincidentes ya muestran lo que haría falta de la firma
        g.show_sig = false;
        let c = render_fragment(slot.number, &g).chars().count();
        if c <= slot.remaining {
            return (g, c);
        }
    }
    (f, cost)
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

/// Tokens que el agente ve de un fragmento entregado: nombre, firma o esquema mostrados y contenido.
fn visible_tokens(f: &Fragment) -> HashSet<String> {
    let mut text = f.symbol.clone().unwrap_or_default();
    for part in [
        f.show_sig.then_some(f.signature.as_deref()).flatten(),
        f.content.as_deref(),
    ]
    .into_iter()
    .flatten()
    {
        text.push('\n');
        text.push_str(part);
    }
    for m in f.schema.iter().flatten() {
        text.push('\n');
        text.push_str(&m.signature);
    }
    for h in &f.hits {
        text.push('\n');
        text.push_str(&h.text);
    }
    unique_tokens(&text).into_iter().collect()
}

/// Por término: entregados donde se ve, entregados donde solo está en lo no mostrado y candidatos
/// que lo contienen. `delivered[k]` es el candidato de `frags[k]`.
fn term_coverage(
    terms: &[String],
    candidates: &[Ranked],
    delivered: &[&Ranked],
    frags: &[Fragment],
) -> Vec<TermCoverage> {
    let seen: Vec<HashSet<String>> = frags.iter().map(visible_tokens).collect();
    terms
        .iter()
        .enumerate()
        .map(|(i, term)| {
            let visible = seen.iter().filter(|s| s.contains(term)).count();
            let present = delivered
                .iter()
                .zip(&seen)
                .filter(|(r, s)| r.present.get(i) == Some(&true) && !s.contains(term))
                .count();
            TermCoverage {
                term: term.clone(),
                visible,
                refs: present,
                candidates: candidates
                    .iter()
                    .filter(|r| r.present.get(i) == Some(&true))
                    .count(),
            }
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
    /// Búsqueda regex: las coincidencias son textos, no tokens.
    regex: bool,
    /// Definición que impone la vía de símbolo: se entrega entera, nunca como extracto.
    definition: bool,
    /// `Detail::Locate`: el contenido se limita a `LOCATE_LINES` (extracto alrededor de las
    /// coincidencias si el fragmento es más largo).
    locate: bool,
}

/// Coincidencias de una línea: los términos de la consulta que contiene o, con regex, los
/// textos encontrados que aparecen en ella.
fn line_matches<'a>(c: &'a Candidate, line: &str, regex: bool) -> Vec<&'a str> {
    let tokens = if regex {
        Vec::new()
    } else {
        unique_tokens(line)
    };
    c.matches
        .iter()
        .filter(|m| {
            if regex {
                line.contains(m.as_str())
            } else {
                tokens.contains(m)
            }
        })
        .map(String::as_str)
        .collect()
}

/// Tramos `[a, b]` (0-based, inclusivos) con cada coincidencia y su contexto; se fusionan los
/// que quedan a menos de una línea de distancia (un `…` no ahorraría nada).
fn excerpt_spans(hits: &[usize], total: usize) -> Vec<[usize; 2]> {
    let mut spans: Vec<[usize; 2]> = Vec::new();
    for &h in hits {
        let a = h.saturating_sub(EXCERPT_CONTEXT);
        let b = (h + EXCERPT_CONTEXT).min(total - 1);
        match spans.last_mut() {
            Some(last) if a <= last[1] + 2 => last[1] = last[1].max(b),
            _ => spans.push([a, b]),
        }
    }
    spans
}

/// Extracto del candidato con estos tramos (en orden de línea).
fn excerpt_fragment(rk: &Ranked, lines: &[&str], spans: &[[usize; 2]]) -> Fragment {
    let c = &rk.candidate;
    let content: Vec<&str> = spans
        .iter()
        .flat_map(|&[a, b]| &lines[a..=b])
        .copied()
        .collect();
    let mut f = make_fragment(
        rk,
        c.end_line(),
        Some(content.join("\n")),
        true,
        c.signature.is_some(),
    );
    f.excerpts = Some(
        spans
            .iter()
            .map(|&[a, b]| [c.start_line() + a as u32, c.start_line() + b as u32])
            .collect(),
    );
    f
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
    if slot.locate && !slot.no_content && orig_total > LOCATE_LINES {
        return fit_locate(rk, slot, &all, &fitting);
    }
    if let Some(hit) = fit_excerpt(rk, slot, &all, &fitting) {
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

/// `Detail::Locate`: un fragmento de más de `LOCATE_LINES` líneas se entrega como extracto
/// alrededor de sus coincidencias (a lo sumo `LOCATE_LINES` líneas); sin coincidencias o si es
/// una definición, sus primeras líneas (la firma primero).
fn fit_locate(
    rk: &Ranked,
    slot: &Slot,
    all: &[&str],
    fitting: &dyn Fn(Fragment) -> Option<(Fragment, usize)>,
) -> Option<(Fragment, usize)> {
    let c = &rk.candidate;
    let total = all.len();
    if total <= LOCATE_LINES {
        return None;
    }
    let hits: Vec<usize> = (0..total)
        .filter(|&i| !line_matches(c, all[i], slot.regex).is_empty())
        .collect();
    if !slot.definition && !hits.is_empty() {
        let mut kept: Vec<[usize; 2]> = Vec::new();
        let mut shown = 0;
        for s in excerpt_spans(&hits, total) {
            let n = s[1] - s[0] + 1;
            if shown + n > LOCATE_LINES {
                break;
            }
            shown += n;
            kept.push(s);
        }
        // si no cabe, menos tramos; si ni uno cabe, va como ref con sus líneas (`hits`)
        return (1..=kept.len())
            .rev()
            .find_map(|keep| fitting(excerpt_fragment(rk, all, &kept[..keep])));
    }
    let show_sig = c.signature.is_some() && c.decl_line < c.start_line();
    (MIN_TRIMMED_LINES..=LOCATE_LINES).rev().find_map(|k| {
        let end = c.start_line() + k as u32 - 1;
        fitting(make_fragment(
            rk,
            end,
            Some(all[..k].join("\n")),
            true,
            show_sig,
        ))
    })
}

/// Extracto de un fragmento largo que no cabe entero o, con regex (el agente fijó el texto
/// exacto), con coincidencias dispersas. Con texto no: los términos pueden faltar justo en la
/// línea que importa (un valor bajo su comentario). Las definiciones nunca se extractan.
fn fit_excerpt(
    rk: &Ranked,
    slot: &Slot,
    all: &[&str],
    fitting: &dyn Fn(Fragment) -> Option<(Fragment, usize)>,
) -> Option<(Fragment, usize)> {
    let c = &rk.candidate;
    let total = all.len();
    if total <= EXCERPT_MIN_LINES || slot.definition {
        return None;
    }
    let hits: Vec<usize> = (0..total)
        .filter(|&i| !line_matches(c, all[i], slot.regex).is_empty())
        .collect();
    if hits.is_empty() {
        return None;
    }
    let spans = excerpt_spans(&hits, total);
    let shown: usize = spans.iter().map(|[a, b]| b - a + 1).sum();
    let sparse = slot.regex && shown * EXCERPT_SPARSE <= total;
    let whole_fits = || {
        let whole = make_fragment(rk, c.end_line(), Some(c.content.clone()), false, false);
        fitting(whole).is_some()
    };
    if !sparse && (shown >= total || whole_fits()) {
        return None;
    }
    // si no caben todos, se conservan los tramos con más coincidencias distintas
    let mut by_matches: Vec<usize> = (0..spans.len()).collect();
    by_matches.sort_by_key(|&k| {
        let [a, b] = spans[k];
        let distinct: HashSet<&str> = all[a..=b]
            .iter()
            .flat_map(|l| line_matches(c, l, slot.regex))
            .collect();
        std::cmp::Reverse(distinct.len())
    });
    (1..=spans.len()).rev().find_map(|keep| {
        let mut chosen = by_matches[..keep].to_vec();
        chosen.sort_unstable();
        let kept: Vec<[usize; 2]> = chosen.iter().map(|&k| spans[k]).collect();
        fitting(excerpt_fragment(rk, all, &kept))
    })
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
    let cut_ratio = match l.detail {
        Detail::Locate => LOCATE_CUT_RATIO,
        _ => CUT_RATIO,
    };
    // el corte adaptativo mide contra el mejor resultado de texto, no contra las definiciones de la vía
    let top = r
        .ranked
        .get(r.content_cap.unwrap_or(0))
        .or(r.ranked.first())
        .map_or(0.0, |x| x.score - x.boost);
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
        if !plan.diversified && !member && top > 0.0 && rk.score < cut_ratio * top {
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
            || (l.detail == Detail::Auto && frags.len() >= AUTO_CONTENT)
            || (l.detail == Detail::Locate
                && (frags.len() > family.delivered || rk.relevance != Relevance::High));
        // 5. coste de cabecera + contenido; recortar líneas o dar el esquema hasta caber
        let mut remaining = avail.saturating_sub(used + family.reserved_from(rk, member));
        // ubicar: el contenido del primero deja al menos la mitad para el resto de la lista
        if l.detail == Detail::Locate && !no_content {
            remaining = remaining.min(avail / 2);
        }
        let slot = Slot {
            number: frags.len() + 1,
            remaining,
            max_lines: l.max_fragment_lines,
            no_content,
            regex: r.route == Route::Regex,
            definition: r.route == Route::Symbol
                || r.content_cap.is_some_and(|cap| frags.len() < cap),
            locate: l.detail == Detail::Locate,
        };
        let full_room = avail.saturating_sub(used + family.reserved_from(rk, member));
        // sin lugar para el contenido: un miembro de familia o el primero al ubicar van como ref
        let as_ref = Slot {
            no_content: true,
            remaining: full_room,
            ..slot
        };
        let fitted = fit_fragment(rk, &slot).or_else(|| {
            (!no_content && (member || slot.locate))
                .then(|| fit_fragment(rk, &as_ref))
                .flatten()
        });
        // ubicar: un resultado sin contenido lleva sus líneas coincidentes, como `rg -n`
        let fitted = fitted.map(|(f, cost)| {
            if (slot.locate || l.detail == Detail::Refs)
                && f.content.is_none()
                && f.schema.is_none()
                && !rk.via_family
            {
                with_hits(rk, f, cost, &as_ref)
            } else {
                (f, cost)
            }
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
            let mut f = make_fragment(rk, c.end_line(), None, false, c.signature.is_some());
            if l.detail == Detail::Locate {
                f.hits = hit_lines(rk, r.route == Route::Regex, 1);
                f.show_sig &= f.hits.is_empty();
            }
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
    // ubicar con regex: las líneas (`hits`) ya muestran el texto; repetirlo en `[…]` es ruido
    if r.route == Route::Regex && matches!(l.detail, Detail::Locate | Detail::Refs) {
        for f in &mut frags {
            f.matches.clear();
        }
    }
    link_refs(&mut frags);
    link_members(&mut frags);
    let families = family_lines(&r.families, &frags);
    let coverage = term_coverage(&r.terms, &r.ranked, &delivered_ranked, &frags);

    let omitted_all = omitted_refs(&r.ranked, &settled);
    let omitted_count = omitted_all.len();

    let distinct: HashSet<&str> = r.ranked.iter().map(|x| x.candidate.origin.path()).collect();
    let any_truncated = frags.iter().any(|f| f.truncated);
    // nunca un `empty` si hubo candidatos
    // búsqueda léxica donde ningún candidato contiene ningún término (ni sus sinónimos o
    // formas): lo que hay solo coincide por la ruta o el ranking; no es un hallazgo
    let nothing_matched = matches!(r.route, Route::Text | Route::Symbol | Route::Mixed)
        && !coverage.is_empty()
        && r.expanded.is_empty()
        && coverage.iter().all(|c| c.candidates == 0)
        && r.ranked
            .iter()
            .all(|rk| rk.present.len() == r.terms.len() && rk.candidate.matches.is_empty());
    let status = if r.ranked.is_empty() || nothing_matched {
        Status::Empty
    } else if r.low_confidence || fallback || frags.is_empty() {
        Status::Weak
    } else if limit.is_some() || any_truncated {
        Status::Truncated
    } else {
        Status::Ok
    };
    // un plazo vencido manda sobre el resto: la IA tiene que saber que falta algo
    let status = if r.partial { Status::Partial } else { status };
    // sin coincidencia real no se entrega nada: un resultado sin relación no es un hallazgo
    let omitted_count = if nothing_matched {
        frags.clear();
        files.clear();
        0
    } else {
        omitted_count
    };
    // búsqueda de texto floja (sin contenido o con algún término sin ver): nombres del código
    let weak =
        matches!(status, Status::Weak | Status::Empty) || coverage.iter().any(|c| c.visible == 0);
    let suggestions = match r.route {
        Route::Text | Route::Semantic | Route::Hybrid if weak => {
            suggestions(&r.terms, &r.expanded, &r.ranked)
        }
        _ => Vec::new(),
    };

    Response {
        schema_version: 6,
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
        chars: CharUsage {
            used: 0,
            budget: chars_for(token_budget(q, r)),
        },
        limit,
        fragments: frags,
        omitted: omitted_all.into_iter().take(MAX_OMITTED_REFS).collect(),
        omitted_count,
        below_min: plan.below.len(),
        cut,
        cut_count,
        route: r.route,
        coverage,
        suggestions,
        expanded: r.expanded.clone(),
        families,
        warnings: r.warnings.clone(),
        stale: r.stale,
        filters: r.filters.clone(),
        offset: q.offset,
        verbose: l.detail == Detail::Full,
        list_omitted: !matches!(l.detail, Detail::Locate | Detail::Refs),
    }
}

#[cfg(test)]
mod tests {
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
            via_family: false,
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
            families: vec![],
            warnings: vec![],
            stale: 0,
            sources: vec![],
            filters: None,
            partial: false,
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
        q.limits.max_tokens = 333;
        let mut rt = family_retrieved(0);
        let long: Vec<String> = (0..200).map(|i| format!("line number {i}")).collect();
        rt.ranked[0].candidate.content = long.join("\n");
        let start = rt.ranked[0].candidate.start_line();
        rt.ranked[0].candidate.origin.set_lines([start, 200]);
        let r = build_context(&q, rt);
        assert_eq!(r.fragments.len(), 3, "{}", render_compact(&r));
        assert!(r.fragments[0].truncated);
        assert!(estimate_tokens(&render_compact(&r)) <= 333);
    }

    #[test]
    fn family_member_with_an_oversized_line_still_gets_a_reference() {
        let mut q = Query::new("x");
        q.limits.max_tokens = 333;
        let mut rt = family_retrieved(0);
        rt.ranked[0].candidate.content = "x".repeat(4_000);
        let response = build_context(&q, rt);
        assert_eq!(response.families[0].members.len(), 3);
        assert!(response.fragments[0].content.is_none());
        assert!(estimate_tokens(&render_compact(&response)) <= 333);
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
        q.limits.max_tokens = 60;
        let r = build_context(&q, retrieved(vec![container(10)]));
        let f = &r.fragments[0];
        assert!(f.truncated);
        assert!(f.schema.as_ref().unwrap().len() < 3);
        assert!(estimate_tokens(&render_compact(&r)) <= 70);
    }
}
