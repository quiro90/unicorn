//! Recuperación directa (sin índice): `Query -> Retrieved`.
use std::collections::BTreeSet;

use anyhow::{Result, anyhow};
use regex::{Regex, RegexBuilder};

use crate::chunk::{
    Chunk, EXACT_SYMBOL_SCORE, chunk_file_in, constant_chunks_at_hits, is_documentation_line,
    split_doc, symbol_chunks_in,
};
use crate::corpus::{Corpus, FileText, Loaded};
use crate::definition::{Defines, Definitions};
use crate::expand::{self, Expansion, Stems, Synonyms};
use crate::model::*;
use crate::prefilter::Prefilter;
use crate::query::{identifier_words, preferred_mode};
use crate::related;
use crate::score::{self, Fields, Term};
use crate::tokenize::{tokenize, unique_tokens};
use crate::walk::SourceFile;

/// Tope interno de fragmentos candidatos antes de `build_context`.
pub const MAX_CANDIDATES: usize = 500;
const MAX_MATCHES: usize = 5;
/// Longitud máxima de una coincidencia de regex mostrada.
const MAX_MATCH_CHARS: usize = 80;
/// Peso de una coincidencia de regex de palabra completa frente a una dentro de un identificador.
const WHOLE_WORD_WEIGHT: usize = 4;
/// Peso de los términos de `--context` frente a los de la consulta (1.0).
const CONTEXT_WEIGHT: f32 = 0.3;
/// Nº de términos en nombre/firma que dan el bono de nombre completo.
const NAME_SATURATION: f32 = 3.0;
/// Definiciones que entrega como máximo la vía de símbolo exacto.
const MAX_ROUTE_FRAGMENTS: usize = 2;
/// Presupuesto de la vía de símbolo exacto: una definición, sin exploración.
const SYMBOL_ROUTE_TOKENS: usize = 500;
/// Presupuesto de la vía mixta: las definiciones más unas pocas refs de texto.
const MIXED_ROUTE_TOKENS: usize = 670;

/// Comienzo del aviso de archivos que no se leyeron por el plazo.
const PARTIAL_WARNING: &str = "partial:";

struct Frag {
    cand: Candidate,
    is_test: bool,
    /// La ruta coincide con `--prefer`.
    preferred: bool,
    /// Generado, vendorizado, lockfile, `.claude/` o `.agents/` (salvo que la consulta lo nombre).
    is_noise: bool,
    /// Fracción (0..1) de la señal de nombre: términos en símbolo/firma (satura en 3).
    name_frac: f32,
    fields: Fields,
    regex_hits: usize,
    /// Modo symbol: puntuación por nombre de símbolo.
    direct_score: Option<f32>,
    used_stems: BTreeSet<String>,
    /// Declara un identificador de la consulta (la definición va antes que los usos).
    defines: Defines,
    /// Lo que sumó `defines` al score.
    boost: f32,
}

enum Outcome {
    Large,
    Binary,
    Skip,
    /// Llegó después del plazo (`--timeout`): no se procesó.
    Late,
    Frags(Vec<Frag>),
}

/// Recupera candidatos. Sin modo explícito, el ruteo prueba primero el símbolo
/// exacto si la consulta parece un identificador, luego la vía mixta (algún
/// identificador de la consulta es un símbolo exacto) y, si no, sigue por `text`.
pub fn retrieve(q: &Query) -> Result<Retrieved> {
    // los errores de regex salen antes de recorrer nada
    build_matcher(q, q.mode.unwrap_or(Mode::Text))?;
    let corpus = Corpus::open(q)?;
    let mut found = route(q, &corpus)?;
    found.stale = corpus.stale();
    found.warnings.extend(corpus.warnings().iter().cloned());
    found.filters = query_filters(q, &corpus);
    found.partial = corpus.partial()
        || found
            .warnings
            .iter()
            .any(|w| w.starts_with(PARTIAL_WARNING));
    Ok(found)
}

fn route(q: &Query, corpus: &Corpus) -> Result<Retrieved> {
    if let Some(mode) = q.mode {
        return search(q, corpus, mode);
    }
    let symbol_first = preferred_mode(&q.text) == Mode::Symbol;
    if symbol_first && let Some(found) = exact_symbol(q, corpus)? {
        return Ok(found);
    }
    if let Some(found) = mixed(q, corpus, symbol_first)? {
        return Ok(found);
    }
    search(q, corpus, Mode::Text)
}

/// Vía de símbolo exacto: solo las definiciones cuyo nombre es la consulta.
fn exact_symbol(q: &Query, corpus: &Corpus) -> Result<Option<Retrieved>> {
    let mut found = search(q, corpus, Mode::Symbol)?;
    found.ranked.retain(|r| r.score >= EXACT_SYMBOL_SCORE);
    found.ranked.truncate(MAX_ROUTE_FRAGMENTS);
    if found.ranked.is_empty() {
        return Ok(None);
    }
    found.token_cap = Some(SYMBOL_ROUTE_TOKENS);
    found.low_confidence = false;
    Ok(Some(found))
}

/// Vía mixta: las definiciones exactas de los identificadores de la consulta
/// (con contenido) seguidas de los resultados de `text` solo como refs.
/// `whole_query_tried`: la consulta entera ya se probó como símbolo exacto.
fn mixed(q: &Query, corpus: &Corpus, whole_query_tried: bool) -> Result<Option<Retrieved>> {
    let words = identifier_words(&q.text);
    let single_word = q.text.split_whitespace().count() == 1;
    if words.is_empty() || (whole_query_tried && single_word) {
        return Ok(None);
    }
    let mut exact: Vec<Ranked> = Vec::new();
    for word in words {
        let sub = Query {
            text: word.to_string(),
            ..q.clone()
        };
        for r in exact_symbol(&sub, corpus)?
            .into_iter()
            .flat_map(|f| f.ranked)
        {
            if !exact.iter().any(|e| overlaps(&e.candidate, &r.candidate)) {
                exact.push(r);
            }
        }
    }
    exact.truncate(MAX_ROUTE_FRAGMENTS);
    if exact.is_empty() {
        return Ok(None);
    }
    let mut found = search_with(q, corpus, Mode::Text, Relations::Skip)?;
    found
        .ranked
        .retain(|r| !exact.iter().any(|e| overlaps(&e.candidate, &r.candidate)));
    for e in &mut exact {
        e.present = found
            .terms
            .iter()
            .map(|t| mentions(&e.candidate, t))
            .collect();
    }
    found.content_cap = Some(exact.len());
    promote_members(&mut found.ranked, &exact);
    exact.append(&mut found.ranked);
    found.ranked = exact;
    found.route = Route::Mixed;
    found.token_cap = Some(MIXED_ROUTE_TOKENS);
    found.low_confidence = false;
    Ok(Some(found))
}

/// Los resultados que son miembros de un contenedor exacto van primero (siguen el
/// orden relativo): su esquema los enlaza como refs numeradas.
fn promote_members(ranked: &mut Vec<Ranked>, containers: &[Ranked]) {
    let is_member = |r: &Ranked| {
        containers.iter().any(|e| {
            e.candidate.origin.path() == r.candidate.origin.path()
                && e.candidate
                    .members
                    .iter()
                    .any(|m| Some(&m.symbol) == r.candidate.symbol.as_ref())
        })
    };
    let (members, rest): (Vec<Ranked>, Vec<Ranked>) = ranked.drain(..).partition(is_member);
    ranked.extend(members);
    ranked.extend(rest);
}

/// Dos candidatos comparten líneas del mismo archivo.
fn overlaps(a: &Candidate, b: &Candidate) -> bool {
    a.origin.path() == b.origin.path()
        && a.start_line() <= b.end_line()
        && b.start_line() <= a.end_line()
}

/// El término aparece en el símbolo o en el contenido del candidato.
fn mentions(c: &Candidate, term: &str) -> bool {
    let in_text = |t: &str| tokenize(t).iter().any(|x| x == term);
    in_text(&c.content) || c.symbol.as_deref().is_some_and(in_text)
}

/// Términos de la consulta (y de `--context`) y el regex que preselecciona líneas.
fn build_matcher(q: &Query, mode: Mode) -> Result<(Vec<Term>, Regex)> {
    if mode == Mode::Regex {
        // `^`/`$` anclan a cada línea, como en `rg`
        let re = RegexBuilder::new(&q.text)
            .multi_line(true)
            .build()
            .map_err(|e| anyhow!("regex inválida: {e}"))?;
        return Ok((vec![], re));
    }
    let main = query_tokens(&q.text);
    let mut terms: Vec<Term> = main
        .iter()
        .map(|t| Term {
            text: t.clone(),
            weight: 1.0,
        })
        .collect();
    if let Some(ctx) = &q.context {
        for t in unique_tokens(ctx) {
            if !terms.iter().any(|x| x.text == t) {
                terms.push(Term {
                    text: t,
                    weight: CONTEXT_WEIGHT,
                });
            }
        }
    }
    Ok((terms, literal_matcher(&main)?))
}

fn literal_matcher(literals: &[String]) -> Result<Regex> {
    let alternatives: Vec<String> = literals.iter().map(|t| regex::escape(t)).collect();
    Ok(RegexBuilder::new(&alternatives.join("|"))
        .case_insensitive(true)
        .build()?)
}

/// Tokens únicos de la consulta; si todo eran stopwords, las palabras tal cual.
fn query_tokens(text: &str) -> Vec<String> {
    let tokens = unique_tokens(text);
    if !tokens.is_empty() {
        return tokens;
    }
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Si la búsqueda de texto se enriquece con el grafo de relaciones (segunda pasada, PageRank, familias).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Relations {
    Use,
    /// En la vía mixta mandan las definiciones exactas y el texto va solo como refs baratas:
    /// ni las familias ni la segunda pasada responden a lo que se pidió.
    Skip,
}

/// Variantes morfológicas que se informan en `EXPANDED` (orden alfabético).
const MAX_STEM_VARIANTS: usize = 8;

fn search(q: &Query, corpus: &Corpus, mode: Mode) -> Result<Retrieved> {
    search_with(q, corpus, mode, Relations::Use)
}

fn search_with(q: &Query, corpus: &Corpus, mode: Mode, relations: Relations) -> Result<Retrieved> {
    // los errores de regex salen antes de recorrer nada
    let (mut terms, matcher) = build_matcher(q, mode)?;
    let main_terms: Vec<String> = terms
        .iter()
        .filter(|t| t.weight >= 1.0)
        .map(|t| t.text.clone())
        .collect();
    let text_route = mode == Mode::Text && relations == Relations::Use;
    let synonyms = Synonyms::new(&main_terms, mode == Mode::Text && q.expansion.synonyms);
    let stems = (mode == Mode::Text && q.expansion.stem).then(|| Stems::new(&main_terms));
    let mut literals = main_terms.clone();
    let mut expanded = Vec::new();
    for synonym in synonyms.terms() {
        literals.push(synonym.text.clone());
        expanded.push(synonym.text.clone());
        if let Some(term) = terms.iter_mut().find(|term| term.text == synonym.text) {
            term.weight = synonym.weight;
        } else {
            terms.push(synonym);
        }
    }
    // `--near`: los identificadores del lugar entran como términos de bajo peso
    if text_route && let Some(near) = &q.near {
        for t in &near.terms {
            if terms.iter().any(|x| &x.text == t) {
                continue;
            }
            literals.push(t.clone());
            expanded.push(t.clone());
            terms.push(Term {
                text: t.clone(),
                weight: score::NEAR_WEIGHT,
            });
        }
    }
    let definitions = Definitions::of_query(&q.text);
    let definitions = (mode != Mode::Symbol && !definitions.is_empty()).then_some(&definitions);
    let report_terms = if mode == Mode::Text {
        main_terms.as_slice()
    } else {
        &[]
    };
    let run_pass = |terms: &[Term], literals: &[String], feedback| -> Result<_> {
        // Un regex del usuario no se puede preseleccionar; los términos sí.
        let prefilter = if mode == Mode::Regex {
            Prefilter::all()
        } else {
            Prefilter::any_substring(literals)
                .with_stems(stems.as_ref().map_or_else(Vec::new, Stems::keys))
                .require_all(&q.must.literals())
        };
        let expanded_matcher = (literals.len() != main_terms.len())
            .then(|| literal_matcher(literals))
            .transpose()?;
        let matcher = expanded_matcher.as_ref().unwrap_or(&matcher);
        let outcomes = corpus.process(&prefilter, &BTreeSet::new(), |f, loaded| {
            process_file(
                f,
                loaded,
                q,
                mode,
                Matching {
                    re: matcher,
                    terms: &main_terms,
                    literals,
                    stems: stems.as_ref(),
                    definitions,
                },
            )
        });
        let (mut frags, warnings) = gather(outcomes);
        apply_scope(q, &mut frags);
        Ok((
            rank(frags, mode, terms, report_terms, q, &synonyms, feedback),
            warnings,
        ))
    };
    let (mut pass, mut warnings) = run_pass(&terms, &literals, text_route && q.expansion.prf)?;
    if !pass.feedback.is_empty() {
        for term in pass.feedback {
            expanded.push(term.text.clone());
            literals.push(term.text.clone());
            terms.push(term);
        }
        (pass, warnings) = run_pass(&terms, &literals, false)?;
    }
    expanded.extend(pass.used_stems.into_iter().take(MAX_STEM_VARIANTS));
    let mut seen = BTreeSet::new();
    expanded.retain(|term| seen.insert(term.clone()));
    let mut ranked = pass.ranked;
    let files_found = ranked
        .iter()
        .map(|r| r.candidate.origin.path())
        .collect::<BTreeSet<_>>()
        .len();
    // el mejor score (absoluto) no llega a relevancia media: búsqueda errónea
    let low_confidence =
        mode != Mode::Regex && ranked.first().is_some_and(|r| r.score < MEDIUM_SCORE);

    let mut families = Vec::new();
    if text_route {
        ranked.extend(expansion_candidates(corpus, q, &ranked, &main_terms));
        // `--near`: los fragmentos del lugar siembran el grafo; no se entregan si no coinciden
        let near_of = |r: &Ranked| {
            q.near.as_ref().is_some_and(|n| {
                let [a, b] = r.candidate.origin.lines().unwrap_or([0, 0]);
                n.overlaps(r.candidate.origin.path(), a, b)
            })
        };
        let seeds: Vec<usize> = (0..ranked.len()).filter(|&i| near_of(&ranked[i])).collect();
        let related = related::relate_seeded(ranked, min_score(q), MAX_CANDIDATES, &seeds);
        (ranked, families) = (related.ranked, related.families);
        ranked.retain(|r| !(near_of(r) && r.candidate.matches.is_empty()));
    } else {
        ranked.truncate(MAX_CANDIDATES);
    }
    if q.limits.detail == Detail::Full {
        attach_whole_files(&mut ranked, corpus);
    }

    Ok(Retrieved {
        ranked,
        files_found,
        low_confidence,
        terms: report_terms.to_vec(),
        expanded,
        route: mode.into(),
        token_cap: None,
        content_cap: None,
        families,
        warnings,
        stale: 0,
        filters: None,
        partial: false,
        sources: vec![],
    })
}

fn min_score(q: &Query) -> f32 {
    q.limits.min_score.unwrap_or(0.0)
}

/// Segunda pasada: llamadores de los mejores símbolos y miembros de su familia en
/// los archivos que la primera no tocó. Entran sin score léxico (0): solo valen
/// por su relación con los resultados.
fn expansion_candidates(
    corpus: &Corpus,
    q: &Query,
    ranked: &[Ranked],
    main_terms: &[String],
) -> Vec<Ranked> {
    let Some(plan) = Expansion::plan(ranked, main_terms) else {
        return Vec::new();
    };
    let known: BTreeSet<&str> = ranked.iter().map(|r| r.candidate.origin.path()).collect();
    let outcomes: Vec<Outcome> = corpus.process(&plan.prefilter, &known, |f, loaded| {
        process_file(
            f,
            loaded,
            q,
            Mode::Text,
            Matching {
                re: &plan.matcher,
                terms: main_terms,
                literals: main_terms,
                stems: None,
                definitions: None,
            },
        )
    });
    let (mut frags, _) = gather(outcomes);
    apply_scope(q, &mut frags);
    let mut extra: Vec<Ranked> = frags
        .into_iter()
        .filter(|f| plan.accepts(&f.cand))
        .map(|f| ranked_from(f, 0.0, main_terms))
        .collect();
    extra.sort_by(|a, b| order_key(a).cmp(&order_key(b)));
    extra
}

/// Junta los fragmentos de todos los archivos y avisa de los omitidos.
/// Lo que se aplicó: los filtros del recorrido más los de fragmento de la consulta.
fn query_filters(q: &Query, corpus: &Corpus) -> Option<Filters> {
    let mut f = corpus.filters().cloned();
    if !q.kind.is_empty() {
        f.get_or_insert_default().kind = q.kind.describe();
    }
    if !q.must.is_empty() {
        f.get_or_insert_default().must = q.must.raw.clone();
    }
    if !q.not.is_empty() {
        f.get_or_insert_default().not = q.not.raw.clone();
    }
    if !q.prefer.is_empty() {
        f.get_or_insert_default().prefer = q.prefer.applied.clone();
    }
    if let Some(n) = &q.near {
        f.get_or_insert_default().near = Some(n.spec.clone());
    }
    f
}

/// Filtros duros por fragmento que pidió quien busca (`--kind`, `--must`, `--not`). Van
/// antes del ranking: lo que se quita no ocupa lugares de `max_fragments`.
fn apply_scope(q: &Query, frags: &mut Vec<Frag>) {
    if q.kind.is_empty() && q.must.is_empty() && q.not.is_empty() {
        return;
    }
    frags.retain(|f| {
        let path = f.cand.origin.path();
        let tokens = f.fields.content_slices();
        // una definición de lo buscado cuenta como fn/type/const aunque el índice no la nombre
        (q.kind.allows(f.cand.kind.as_deref(), path)
            || f.defines != Defines::No && q.kind.wants_code())
            && q.must.all_in(&tokens)
            && !q.not.any_in(&tokens)
    });
}

fn gather(outcomes: Vec<Outcome>) -> (Vec<Frag>, Vec<String>) {
    let (mut large, mut binary, mut late) = (0usize, 0usize, 0usize);
    let mut frags = Vec::new();
    for outcome in outcomes {
        match outcome {
            Outcome::Large => large += 1,
            Outcome::Binary => binary += 1,
            Outcome::Skip => {}
            Outcome::Late => late += 1,
            Outcome::Frags(v) => frags.extend(v),
        }
    }
    let mut warnings = Vec::new();
    if large + binary > 0 {
        warnings.push(format!("skipped: {large} large, {binary} binary"));
    }
    if late > 0 {
        warnings.push(format!(
            "{PARTIAL_WARNING} {late} files not read before --timeout"
        ));
    }
    (frags, warnings)
}

/// Señales compartidas por todos los fragmentos para puntuar según el modo.
struct Scoring<'a> {
    mode: Mode,
    terms: &'a [Term],
    /// Solo en modo `text`.
    analysis: Option<score::Analysis>,
    /// Máximo bruto de la señal de ordenación (BM25F o aciertos de regex).
    raw_max: f32,
}

impl<'a> Scoring<'a> {
    fn new(frags: &[Frag], mode: Mode, terms: &'a [Term], synonyms: &Synonyms<'_>) -> Self {
        let analysis = (mode == Mode::Text).then(|| {
            let docs: Vec<&Fields> = frags.iter().map(|f| &f.fields).collect();
            score::analyze_expanded(&docs, terms, synonyms)
        });
        let raw_max = match (mode, &analysis) {
            (Mode::Text, Some(a)) => a.bm25f.iter().copied().fold(0.0, f32::max),
            (Mode::Regex, _) => frags
                .iter()
                .map(|f| f.regex_hits as f32)
                .fold(0.0, f32::max),
            _ => 0.0,
        };
        Scoring {
            mode,
            terms,
            analysis,
            raw_max,
        }
    }

    /// Score del fragmento `i` antes de las penalizaciones de tests y ruido.
    fn base_score(&self, i: usize, f: &Frag) -> f32 {
        match self.mode {
            Mode::Text => {
                let a = self.analysis.as_ref().expect("análisis en modo texto");
                score::combine(
                    a.coverage[i],
                    a.bm25f[i],
                    self.raw_max,
                    f.name_frac,
                    score::path_hit(&f.fields.path, self.terms),
                )
            }
            // toda coincidencia de regex es al menos de relevancia media
            Mode::Regex => {
                let ratio = if self.raw_max > 0.0 {
                    f.regex_hits as f32 / self.raw_max
                } else {
                    0.0
                };
                0.5 + 0.5 * ratio
            }
            Mode::Symbol => f.direct_score.unwrap_or(0.0),
        }
    }
}

struct RankedPass {
    ranked: Vec<Ranked>,
    feedback: Vec<Term>,
    used_stems: BTreeSet<String>,
}

/// Puntuación absoluta (ver `score.rs`) y orden determinista.
fn rank(
    frags: Vec<Frag>,
    mode: Mode,
    terms: &[Term],
    report_terms: &[String],
    q: &Query,
    synonyms: &Synonyms<'_>,
    feedback: bool,
) -> RankedPass {
    let query_mentions_test = q.text.to_lowercase().contains("test");
    let scoring = Scoring::new(&frags, mode, terms, synonyms);
    let mut scored: Vec<_> = frags
        .into_iter()
        .enumerate()
        .map(|(i, f)| {
            let mut s = scoring.base_score(i, &f);
            if f.is_test && !query_mentions_test {
                s *= score::TEST_PENALTY;
            }
            if f.is_noise {
                s *= score::NOISE_PENALTY;
            }
            (f, s, i)
        })
        .collect();
    // `--prefer` reordena sin quitar: el preferido pasa adelante, pero no supera al mejor sin
    // boost por más de un margen, así el corte por salto de score y los umbrales no cambian
    let top = scored.iter().map(|(_, s, _)| *s).fold(0.0f32, f32::max);
    for (f, s, _) in &mut scored {
        if f.preferred {
            *s = (*s * score::PREFER_BOOST).min(top + score::PREFER_MARGIN);
        }
    }
    // la definición de lo buscado va antes que sus usos (si ya es de relevancia media: una
    // definición floja no salta adelante); el bono queda aparte para el corte por salto
    for (f, s, _) in &mut scored {
        let bonus = match f.defines {
            Defines::Definition if *s >= MEDIUM_SCORE => score::DEFINITION_BONUS,
            Defines::Declaration if *s >= MEDIUM_SCORE => score::DECLARATION_BONUS,
            _ => 0.0,
        };
        let boosted = (*s + bonus).min(1.0);
        f.boost = boosted - *s;
        *s = boosted;
    }
    scored.sort_by(|(a, sa, _), (b, sb, _)| {
        sb.total_cmp(sa)
            .then(b.defines.cmp(&a.defines))
            .then_with(|| {
                (a.cand.origin.path(), a.cand.start_line())
                    .cmp(&(b.cand.origin.path(), b.cand.start_line()))
            })
    });
    let feedback = if feedback
        && scoring
            .analysis
            .as_ref()
            .is_some_and(|a| scored.first().is_some_and(|(_, _, i)| a.coverage[*i] < 1.0))
    {
        expand::feedback(scored.iter().map(|(frag, _, _)| &frag.fields), terms)
    } else {
        Vec::new()
    };
    let mut used_stems = BTreeSet::new();
    let ranked = scored
        .into_iter()
        .map(|(mut frag, score, _)| {
            used_stems.append(&mut frag.used_stems);
            ranked_from(frag, score, report_terms)
        })
        .collect();
    RankedPass {
        ranked,
        feedback,
        used_stems,
    }
}

/// Desempate determinista: archivo y primera línea.
fn order_key(r: &Ranked) -> (&str, u32) {
    (r.candidate.origin.path(), r.candidate.start_line())
}

fn ranked_from(f: Frag, score: f32, report_terms: &[String]) -> Ranked {
    Ranked {
        relevance: Relevance::from_score(score),
        score,
        present: report_terms
            .iter()
            .map(|t| f.fields.has_content(t))
            .collect(),
        via_family: false,
        boost: f.boost,
        candidate: f.cand,
    }
}

/// `detail=full`: el archivo completo viaja en el candidato de mayor score.
fn attach_whole_files(ranked: &mut [Ranked], corpus: &Corpus) {
    let mut done = BTreeSet::new();
    for r in ranked {
        if !done.insert(r.candidate.origin.path().to_owned()) {
            continue;
        }
        if let Some(text) = corpus.whole_text(r.candidate.origin.path()) {
            let end = text.lines().count().max(1) as u32;
            r.candidate.origin.set_lines([1, end]);
            r.candidate.content = text.lines().collect::<Vec<_>>().join("\n");
        }
    }
}

/// Qué se busca en cada archivo: patrón de líneas, términos puntuables,
/// literales para fragmentar y raíces opcionales.
#[derive(Clone, Copy)]
struct Matching<'a> {
    re: &'a Regex,
    terms: &'a [String],
    literals: &'a [String],
    stems: Option<&'a Stems<'a>>,
    definitions: Option<&'a Definitions>,
}

fn process_file(
    f: &SourceFile,
    loaded: Loaded,
    q: &Query,
    mode: Mode,
    matching: Matching<'_>,
) -> Outcome {
    if q.deadline.is_some_and(|d| std::time::Instant::now() >= d) {
        return Outcome::Late;
    }
    let Matching {
        re,
        terms,
        literals,
        stems,
        definitions,
    } = matching;
    let FileText {
        text: content,
        structure,
        line_tokens,
    } = match loaded {
        Loaded::Large => return Outcome::Large,
        Loaded::Binary => return Outcome::Binary,
        Loaded::Text(t) => t,
    };
    if stems.is_none() && !re.is_match(&content) {
        return Outcome::Skip;
    }
    if !q.must.is_empty() && !q.must.maybe_all_in(&content.to_lowercase()) {
        return Outcome::Skip;
    }
    let lines: Vec<&str> = content.lines().collect();
    let line_tokens = line_tokens
        .as_deref()
        .map(|s| s.split_terminator('\n').collect::<Vec<_>>())
        .filter(|tokens| tokens.len() == lines.len());
    let max_lines = q.limits.max_fragment_lines;
    // (fragmento, puntuación directa solo en modo symbol)
    let chunks: Vec<(Chunk, Option<f32>)> = if mode == Mode::Symbol {
        symbol_chunks_in(&f.rel, &content, &structure, &q.text, terms, max_lines)
            .into_iter()
            .map(|(c, s)| (c, Some(s)))
            .collect()
    } else {
        let hits: Vec<bool> = lines
            .iter()
            .enumerate()
            .map(|(i, line)| {
                re.is_match(line)
                    || stems.is_some_and(|stems| {
                        if let Some(tokens) = &line_tokens {
                            tokens[i]
                                .split_ascii_whitespace()
                                .any(|token| stems.matches(token))
                        } else {
                            tokenize(line).iter().any(|token| stems.matches(token))
                        }
                    })
            })
            .collect();
        if !hits.iter().any(|&h| h) {
            return Outcome::Skip;
        }
        let mut chunks = chunk_file_in(&f.rel, &content, &structure, &hits, literals, max_lines);
        if q.kind.wants_const() {
            chunks.extend(constant_chunks_at_hits(&f.rel, &content, &structure, &hits));
        }
        chunks.into_iter().map(|c| (c, None)).collect()
    };
    let file = FileContext {
        file: f,
        mode,
        re,
        terms,
        lines: &lines,
        line_tokens: line_tokens.as_deref(),
        stems,
        definitions,
        test_path: is_test_path(&f.rel),
        is_noise: is_noise_path(&f.rel, &q.text),
        preferred: q.prefer.matches(&f.rel),
        near: q.near.as_ref(),
        // primera línea de un bloque de tests (`#[cfg(test)]` / `mod tests`)
        test_from: lines.iter().position(|l| {
            let t = l.trim_start();
            t.starts_with("#[cfg(test)]") || t.starts_with("mod tests")
        }),
    };
    Outcome::Frags(
        chunks
            .into_iter()
            .map(|(c, direct_score)| file.fragment(c, direct_score))
            .collect(),
    )
}

/// Datos de un archivo ya leído, compartidos por todos sus fragmentos.
struct FileContext<'a> {
    file: &'a SourceFile,
    mode: Mode,
    re: &'a Regex,
    terms: &'a [String],
    lines: &'a [&'a str],
    line_tokens: Option<&'a [&'a str]>,
    stems: Option<&'a Stems<'a>>,
    definitions: Option<&'a Definitions>,
    test_path: bool,
    is_noise: bool,
    preferred: bool,
    /// `--near`: los fragmentos que nombran sus identificadores suben como con `--prefer`.
    near: Option<&'a crate::near::Near>,
    test_from: Option<usize>,
}

impl FileContext<'_> {
    /// El fragmento está fuera del lugar de `--near` y nombra alguno de sus identificadores.
    fn near_linked(&self, c: &Chunk, body: &[&str]) -> bool {
        let Some(near) = self.near else { return false };
        if near.overlaps(&self.file.display, c.start as u32 + 1, c.end as u32 + 1) {
            return false;
        }
        let text = body.join(" ").to_lowercase();
        // solo código y solo identificadores de varias partes (su forma `snake_case`): los docs
        // nombran de todo y una palabra suelta enlaza con cualquier cosa
        crate::scope::is_code_path(&self.file.rel)
            && near.terms.iter().any(|t| {
                t.contains('_')
                    && t.chars().count() >= crate::near::LINK_MIN_CHARS
                    && text.contains(t.as_str())
            })
    }

    fn fragment(&self, c: Chunk, direct_score: Option<f32>) -> Frag {
        let body_lines = &self.lines[c.start..=c.end];
        let (doc, body) = self.content_tokens(&c);
        let mut fields = Fields {
            name: c.symbol.as_deref().map(tokenize).unwrap_or_default(),
            signature: c.signature.as_deref().map(tokenize).unwrap_or_default(),
            doc,
            body,
            path: tokenize(&self.file.display),
        };
        let mut used_stems = BTreeSet::new();
        if let Some(stems) = self.stems {
            for field in [
                &mut fields.name,
                &mut fields.signature,
                &mut fields.doc,
                &mut fields.body,
                &mut fields.path,
            ] {
                stems.add_matches(field, &mut used_stems);
            }
        }
        // `nodes_per_submit` de la consulta está dentro de `max_nodes_per_submit`
        for field in [
            &mut fields.name,
            &mut fields.signature,
            &mut fields.doc,
            &mut fields.body,
        ] {
            add_compound_matches(field, self.terms);
        }
        let (matches, regex_hits) = match self.mode {
            Mode::Regex => self.regex_matches(body_lines),
            Mode::Text | Mode::Symbol => (
                self.terms
                    .iter()
                    .filter(|t| fields.has_content(t))
                    .take(MAX_MATCHES)
                    .cloned()
                    .collect(),
                0,
            ),
        };
        let name_hits = fields.count_in_name_or_signature(self.terms);
        Frag {
            is_test: self.test_path || c.is_test || self.test_from.is_some_and(|t| c.start >= t),
            is_noise: self.is_noise,
            preferred: self.preferred || self.near_linked(&c, body_lines),
            name_frac: (name_hits as f32 / NAME_SATURATION).min(1.0),
            direct_score,
            regex_hits,
            used_stems,
            defines: self
                .definitions
                .map_or(Defines::No, |d| d.classify(body_lines)),
            boost: 0.0,
            cand: Candidate {
                origin: Origin::local(
                    self.file.display.clone(),
                    c.start as u32 + 1,
                    c.end as u32 + 1,
                ),
                content: body_lines.join("\n"),
                symbol: c.symbol,
                kind: c.kind,
                matches,
                signature: c.signature,
                name_match: name_hits > 0,
                decl_line: c.decl as u32 + 1,
                members: c.members,
            },
            fields,
        }
    }

    fn content_tokens(&self, chunk: &Chunk) -> (Vec<String>, Vec<String>) {
        let Some(tokens) = self.line_tokens else {
            let (doc, body) = split_doc(chunk, self.lines);
            return (tokenize(&doc), tokenize(&body));
        };
        let mut doc = Vec::new();
        let mut body = Vec::new();
        let range = chunk.start..=chunk.end;
        for (offset, (tokens, line)) in tokens[range.clone()]
            .iter()
            .zip(&self.lines[range])
            .enumerate()
        {
            let field = if is_documentation_line(chunk, chunk.start + offset, line) {
                &mut doc
            } else {
                &mut body
            };
            field.extend(tokens.split_ascii_whitespace().map(str::to_owned));
        }
        (doc, body)
    }

    /// Coincidencias de regex distintas (para mostrar) y su número total.
    fn regex_matches(&self, body: &[&str]) -> (Vec<String>, usize) {
        let mut shown: Vec<String> = Vec::new();
        let mut total = 0usize;
        for (line, m) in body
            .iter()
            .flat_map(|l| self.re.find_iter(l).map(move |m| (*l, m)))
        {
            // una coincidencia dentro de un identificador más largo (`xla` en `coopMatLoad`)
            // pesa menos que una palabra completa
            let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
            let inside =
                word(line[..m.start()].chars().last()) || word(line[m.end()..].chars().next());
            total += if inside { 1 } else { WHOLE_WORD_WEIGHT };
            let s: String = m.as_str().chars().take(MAX_MATCH_CHARS).collect();
            if shown.len() < MAX_MATCHES && !s.is_empty() && !shown.contains(&s) {
                shown.push(s);
            }
        }
        (shown, total)
    }
}

/// Un término compuesto de la consulta (`nodes_per_submit`) que aparece como parte de un
/// identificador más largo, alineado a sus `_` (`max_nodes_per_submit`, `nodes_per_submit_max`),
/// cuenta como presente: quien busca recuerda el nombre sin el prefijo o el sufijo.
fn add_compound_matches(field: &mut Vec<String>, terms: &[String]) {
    let mut found = Vec::new();
    for term in terms.iter().filter(|t| t.trim_matches('_').contains('_')) {
        if field.contains(term) {
            continue;
        }
        let (prefix, suffix, inner) = (format!("{term}_"), format!("_{term}"), format!("_{term}_"));
        found.extend(
            field
                .iter()
                .filter(|tok| {
                    tok.starts_with(&prefix) || tok.ends_with(&suffix) || tok.contains(&inner)
                })
                .map(|_| term.clone()),
        );
    }
    field.extend(found);
}

/// Ruido: generado (`*.g.dart`, `*.Designer.cs`, `generated/`), vendorizado
/// (`vendor/`, `third_party/`), lockfiles, `.claude/` y `.agents/`; no lo es si
/// la consulta nombra esa categoría.
pub fn is_noise_path(rel: &str, query: &str) -> bool {
    let lower = rel.to_lowercase();
    let q = query.to_lowercase();
    let mut parts = lower.split('/').collect::<Vec<_>>();
    let name = parts.pop().unwrap_or("");
    let dir = |d: &str| parts.contains(&d);
    // (coincide la ruta, palabras de la consulta que la «nombran»)
    let kinds: [(bool, &[&str]); 5] = [
        (
            name.ends_with(".g.dart") || name.ends_with(".designer.cs") || dir("generated"),
            &["generated", "designer", ".g.dart"],
        ),
        (
            dir("vendor") || dir("third_party"),
            &["vendor", "third_party", "third party"],
        ),
        (
            name.ends_with(".lock") || name == "package-lock.json" || name == "pnpm-lock.yaml",
            &["lock"],
        ),
        (dir(".claude"), &["claude"]),
        (dir(".agents"), &["agents"]),
    ];
    kinds
        .iter()
        .any(|(hit, words)| *hit && !words.iter().any(|w| q.contains(w)))
}

/// Ruta de tests: segmento `test`/`tests`/`spec`/`__tests__` o sufijos habituales.
fn is_test_path(rel: &str) -> bool {
    let lower = rel.to_lowercase();
    let mut parts = lower.split('/').collect::<Vec<_>>();
    let name = parts.pop().unwrap_or("");
    parts
        .iter()
        .any(|p| matches!(*p, "test" | "tests" | "spec" | "__tests__"))
        || name.starts_with("test_")
        || ["_test.", ".test.", "_spec.", ".spec."]
            .iter()
            .any(|s| name.contains(s))
}

#[cfg(test)]
mod test_path_tests {
    use super::{is_noise_path, is_test_path};

    #[test]
    fn a_compound_term_matches_inside_a_longer_identifier() {
        let terms = vec!["nodes_per_submit".to_owned()];
        let mut field = vec!["max_nodes_per_submit".to_owned(), "max".to_owned()];
        crate::retrieve::add_compound_matches(&mut field, &terms);
        assert!(field.contains(&"nodes_per_submit".to_owned()));
        let mut other = vec!["nodes_per_submitter".to_owned()];
        crate::retrieve::add_compound_matches(&mut other, &terms);
        assert!(!other.contains(&"nodes_per_submit".to_owned()));
    }

    #[test]
    fn detects_noise_paths_unless_named() {
        for p in [
            "lib/model.g.dart",
            "Data/Foo.Designer.cs",
            "src/generated/api.rs",
            "vendor/x/y.go",
            "third_party/z.c",
            "Cargo.lock",
            "web/package-lock.json",
            ".claude/skills/a.md",
            ".agents/b.md",
        ] {
            assert!(is_noise_path(p, "set opacity"), "{p}");
        }
        for p in [
            "src/context.rs",
            "lib/vendors.rs",
            "docs/claude.md",
            "src/lock_free.rs",
        ] {
            assert!(!is_noise_path(p, "set opacity"), "{p}");
        }
        assert!(!is_noise_path("Cargo.lock", "cargo lock versions"));
        assert!(!is_noise_path(".claude/skills/a.md", "claude skill"));
        assert!(!is_noise_path("vendor/x.go", "vendor patch"));
    }

    #[test]
    fn detects_test_paths() {
        for p in [
            "tests/search.rs",
            "a/__tests__/x.ts",
            "src/foo_test.go",
            "web/a.spec.ts",
            "test_x.py",
        ] {
            assert!(is_test_path(p), "{p}");
        }
        for p in ["src/context.rs", "src/latest_build.rs", "contest/main.rs"] {
            assert!(!is_test_path(p), "{p}");
        }
    }
}

#[cfg(test)]
mod route_helper_tests {
    use super::promote_members;
    use crate::model::{Candidate, Member, Origin, Ranked, Relevance};

    fn ranked(path: &str, symbol: &str, members: &[&str]) -> Ranked {
        Ranked {
            candidate: Candidate {
                origin: Origin::local(path, 1, 1),
                content: String::new(),
                symbol: Some(symbol.into()),
                kind: None,
                matches: vec![],
                signature: None,
                name_match: false,
                decl_line: 1,
                members: members
                    .iter()
                    .map(|m| Member {
                        symbol: (*m).into(),
                        signature: String::new(),
                        lines: [1, 1],
                    })
                    .collect(),
            },
            score: 0.5,
            relevance: Relevance::Medium,
            present: vec![],
            via_family: true,
            boost: 0.0,
        }
    }

    #[test]
    fn members_of_an_exact_container_come_first_in_their_relative_order() {
        let container = ranked("a.rs", "Poller", &["Poller::poll", "Poller::stop"]);
        let mut rest = vec![
            ranked("b.rs", "other", &[]),
            ranked("a.rs", "Poller::stop", &[]),
            ranked("c.rs", "Poller::poll", &[]), // mismo símbolo, otro archivo
            ranked("a.rs", "Poller::poll", &[]),
        ];
        promote_members(&mut rest, &[container]);
        let order: Vec<(&str, &str)> = rest
            .iter()
            .map(|r| {
                (
                    r.candidate.origin.path(),
                    r.candidate.symbol.as_deref().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            order,
            [
                ("a.rs", "Poller::stop"),
                ("a.rs", "Poller::poll"),
                ("b.rs", "other"),
                ("c.rs", "Poller::poll")
            ]
        );
    }
}
