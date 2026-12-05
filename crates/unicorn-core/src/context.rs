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
    /// Índices de `ranked` que superan `min_score`, en orden de entrega.
    order: Vec<usize>,
    /// Índices de `ranked` bajo `min_score`.
    below: Vec<usize>,
    /// MMR cambió el orden: la diversidad sustituye al corte por salto de score.
    diversified: bool,
}

fn is_eligible(q: &Query, rk: &Ranked) -> bool {
    q.limits.min_score.is_none_or(|min| rk.score >= min)
}

fn mmr_item(r: &Retrieved, i: usize) -> mmr::Item<'_> {
    let rk = &r.ranked[i];
    mmr::Item {
        relevance: rk.score,
        file: rk.candidate.origin.path(),
        tokens: unique_tokens(&rk.candidate.content).into_iter().collect(),
    }
}

fn plan(q: &Query, r: &Retrieved) -> Plan {
    let (order, below): (Vec<usize>, Vec<usize>) =
        (0..r.ranked.len()).partition(|&i| is_eligible(q, &r.ranked[i]));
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
    let order = [&order[..fixed], &reordered, &order[window..]].concat();
    Plan {
        order,
        below,
        diversified,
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
    for attempt in 1..=MAX_FIT_ATTEMPTS {
        let mut resp = assemble(q, &r, &plan, budget.saturating_sub(reserve), label);
        resp.chars.budget = budget;
        let len = settle_used_chars(&mut resp);
        if len <= budget {
            return resp;
        }
        if attempt == MAX_FIT_ATTEMPTS {
            resp.warnings
                .push("presupuesto demasiado pequeño para la cabecera".into());
            return resp;
        }
        reserve += len - budget;
    }
    unreachable!("MAX_FIT_ATTEMPTS > 0")
}

/// Vueltas para que la cabecera y el contenido quepan juntos en el presupuesto.
const MAX_FIT_ATTEMPTS: usize = 64;

/// Fija `chars.used` y devuelve el largo del render. El número forma parte del render: dos
/// pasadas lo estabilizan, y si la segunda no cambió nada no hace falta un tercer render.
fn settle_used_chars(resp: &mut Response) -> usize {
    let first = render_compact(resp).chars().count();
    resp.chars.used = first;
    let second = render_compact(resp).chars().count();
    resp.chars.used = second;
    if second == first {
        second
    } else {
        render_compact(resp).chars().count()
    }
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
            let text = crate::tokens::clip(line, HIT_CHARS);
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

/// Lo que `assemble` lleva entregado mientras recorre el plan.
#[derive(Default)]
struct Delivery<'a> {
    frags: Vec<Fragment>,
    files: HashSet<&'a str>,
    /// Caracteres usados por los fragmentos entregados.
    used: usize,
    /// Rangos entregados por archivo, para descartar fragmentos contenidos en otro.
    delivered: Vec<(&'a str, u32, u32)>,
    delivered_ranked: Vec<&'a Ranked>,
}

impl<'a> Delivery<'a> {
    /// El candidato cae dentro de un fragmento ya entregado del mismo archivo (solo lo local
    /// tiene rangos).
    fn covers(&self, c: &Candidate) -> bool {
        c.origin.lines().is_some()
            && self.delivered.iter().any(|(p, a, b)| {
                *p == c.origin.path() && *a <= c.start_line() && c.end_line() <= *b
            })
    }

    fn add(&mut self, rk: &'a Ranked, f: Fragment, cost: usize) {
        self.used += cost;
        self.files.insert(rk.candidate.origin.path());
        self.delivered_ranked.push(rk);
        self.frags.push(f);
    }
}

/// Umbral del corte adaptativo según el nivel de detalle.
fn cut_ratio(detail: Detail) -> f32 {
    match detail {
        Detail::Locate => LOCATE_CUT_RATIO,
        _ => CUT_RATIO,
    }
}

/// Score de referencia del corte adaptativo: el mejor resultado de texto, no las definiciones
/// que impone la vía.
fn top_score(r: &Retrieved) -> f32 {
    r.ranked
        .get(r.content_cap.unwrap_or(0))
        .or(r.ranked.first())
        .map_or(0.0, |x| x.score - x.boost)
}

/// Ajusta el candidato número `number` al espacio que queda (`room` de `avail`): recorta líneas
/// o da el esquema hasta caber. `None` si no entra.
fn fit_candidate(
    q: &Query,
    r: &Retrieved,
    rk: &Ranked,
    number: usize,
    room: usize,
    avail: usize,
) -> Option<(Fragment, usize)> {
    let l = &q.limits;
    let delivered = number - 1;
    // refs sin contenido: detail=refs, tope de la vía o resto tras el top
    let no_content = l.detail == Detail::Refs
        || r.content_cap.is_some_and(|cap| delivered >= cap)
        || (l.detail == Detail::Auto && delivered >= AUTO_CONTENT)
        || (l.detail == Detail::Locate && (delivered > 0 || rk.relevance != Relevance::High));
    // ubicar: el contenido del primero deja al menos la mitad para el resto de la lista
    let remaining = if l.detail == Detail::Locate && !no_content {
        room.min(avail / 2)
    } else {
        room
    };
    let slot = Slot {
        number,
        remaining,
        max_lines: l.max_fragment_lines,
        no_content,
        regex: r.route == Route::Regex,
        definition: r.route == Route::Symbol || r.content_cap.is_some_and(|cap| delivered < cap),
        locate: l.detail == Detail::Locate,
    };
    // sin lugar para el contenido: el primero al ubicar va como ref
    let as_ref = Slot {
        no_content: true,
        remaining: room,
        ..slot
    };
    let fitted = fit_fragment(rk, &slot).or_else(|| {
        (!no_content && slot.locate)
            .then(|| fit_fragment(rk, &as_ref))
            .flatten()
    });
    // ubicar: un resultado sin contenido lleva sus líneas coincidentes, como `rg -n`
    fitted.map(|(f, cost)| {
        if (slot.locate || l.detail == Detail::Refs) && f.content.is_none() && f.schema.is_none() {
            with_hits(rk, f, cost, &as_ref)
        } else {
            (f, cost)
        }
    })
}

/// Todo quedó bajo el umbral: refs de respaldo que entren (nunca un vacío silencioso).
/// Devuelve si entregó alguna.
fn fallback_refs<'a>(
    q: &Query,
    r: &'a Retrieved,
    plan: &Plan,
    delivery: &mut Delivery<'a>,
    avail: usize,
) -> bool {
    let mut any = false;
    for rk in plan.below.iter().take(FALLBACK_REFS).map(|&i| &r.ranked[i]) {
        let c = &rk.candidate;
        let mut f = make_fragment(rk, c.end_line(), None, false, c.signature.is_some());
        if q.limits.detail == Detail::Locate {
            f.hits = hit_lines(rk, r.route == Route::Regex, 1);
            f.show_sig &= f.hits.is_empty();
        }
        let cost = render_fragment(delivery.frags.len() + 1, &f)
            .chars()
            .count();
        if delivery.used + cost > avail {
            break;
        }
        delivery.add(rk, f, cost);
        any = true;
    }
    any
}

/// Búsqueda léxica donde ningún candidato contiene ningún término (ni sus sinónimos o formas):
/// lo que hay solo coincide por la ruta o el ranking; no es un hallazgo.
fn nothing_matched(r: &Retrieved, coverage: &[TermCoverage]) -> bool {
    matches!(r.route, Route::Text | Route::Symbol | Route::Mixed)
        && !coverage.is_empty()
        && r.expanded.is_empty()
        && coverage.iter().all(|c| c.candidates == 0)
        && r.ranked
            .iter()
            .all(|rk| rk.present.len() == r.terms.len() && rk.candidate.matches.is_empty())
}

/// Estado de la respuesta; nunca un `empty` si hubo candidatos con coincidencias.
fn status_of(
    r: &Retrieved,
    nothing_matched: bool,
    fallback: bool,
    frags: &[Fragment],
    limited: bool,
) -> Status {
    // un plazo vencido manda sobre el resto: la IA tiene que saber que falta algo
    if r.partial {
        Status::Partial
    } else if r.ranked.is_empty() || nothing_matched {
        Status::Empty
    } else if r.low_confidence || fallback || frags.is_empty() {
        Status::Weak
    } else if limited || frags.iter().any(|f| f.truncated) {
        Status::Truncated
    } else {
        Status::Ok
    }
}

fn assemble(q: &Query, r: &Retrieved, plan: &Plan, avail: usize, label: LimitKind) -> Response {
    let l = &q.limits;
    let mut delivery = Delivery::default();
    let mut limit: Option<LimitKind> = None;
    let mut skipped_files = false;
    let mut cut: Option<CutKind> = None;
    let mut cut_count = 0usize;
    let cut_ratio = cut_ratio(l.detail);
    let top = top_score(r);
    // true = entregado, descartado o fusionado (no cuenta como omitido)
    let mut settled = vec![false; r.ranked.len()];
    for &i in &plan.below {
        settled[i] = true;
    }

    for &i in &plan.order {
        let rk = &r.ranked[i];
        let c = &rk.candidate;
        // corte adaptativo: salto de score respecto al primero (sin diversidad MMR)
        if !plan.diversified && top > 0.0 && rk.score < cut_ratio * top {
            settled[i] = true;
            cut = Some(CutKind::ScoreGap);
            cut_count += 1;
            continue;
        }
        if delivery.covers(c) {
            settled[i] = true;
            continue;
        }
        if delivery.frags.len() >= l.max_fragments {
            limit = Some(LimitKind::Fragments);
            break;
        }
        let is_new = !delivery.files.contains(c.origin.path());
        // full: el archivo se entrega una sola vez
        if !is_new && l.detail == Detail::Full {
            settled[i] = true;
            continue;
        }
        // archivo nuevo con el cupo lleno: omitir y seguir
        if is_new && delivery.files.len() >= l.max_files {
            skipped_files = true;
            continue;
        }
        let number = delivery.frags.len() + 1;
        let room = avail.saturating_sub(delivery.used);
        let Some((f, cost)) = fit_candidate(q, r, rk, number, room, avail) else {
            limit = Some(label);
            break;
        };
        settled[i] = true;
        delivery
            .delivered
            .push((c.origin.path(), f.lines()[0], f.lines()[1]));
        delivery.add(rk, f, cost);
    }
    let fallback = delivery.frags.is_empty()
        && limit.is_none()
        && fallback_refs(q, r, plan, &mut delivery, avail);
    if limit.is_none() && skipped_files {
        limit = Some(LimitKind::Files);
    }
    let Delivery {
        mut frags,
        mut files,
        delivered_ranked,
        ..
    } = delivery;
    // ubicar con regex: las líneas (`hits`) ya muestran el texto; repetirlo en `[…]` es ruido
    if r.route == Route::Regex && matches!(l.detail, Detail::Locate | Detail::Refs) {
        for f in &mut frags {
            f.matches.clear();
        }
    }
    link_refs(&mut frags);
    link_members(&mut frags);
    let coverage = term_coverage(&r.terms, &r.ranked, &delivered_ranked, &frags);

    let omitted_all = omitted_refs(&r.ranked, &settled);
    let distinct: HashSet<&str> = r.ranked.iter().map(|x| x.candidate.origin.path()).collect();
    let nothing_matched = nothing_matched(r, &coverage);
    let status = status_of(r, nothing_matched, fallback, &frags, limit.is_some());
    // sin coincidencia real no se entrega nada: un resultado sin relación no es un hallazgo
    let omitted_count = if nothing_matched {
        frags.clear();
        files.clear();
        0
    } else {
        omitted_all.len()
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
        schema_version: RESPONSE_SCHEMA,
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
        warnings: r.warnings.clone(),
        stale: r.stale,
        filters: r.filters.clone(),
        verbose: l.detail == Detail::Full,
        list_omitted: !matches!(l.detail, Detail::Locate | Detail::Refs),
    }
}

#[cfg(test)]
mod tests;
