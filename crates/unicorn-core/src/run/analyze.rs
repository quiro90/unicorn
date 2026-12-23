//! Análisis y ranking de lo que devolvió la herramienta (no de todo el directorio): el motor de
//! siempre (BM25F, cobertura, definición primero, ruido) puntúa los fragmentos de esos archivos,
//! cada línea queda en el fragmento que la contiene y el orden sale de ahí.
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::found::{Content, Hit};
use super::words::{self, is_zone};
use crate::definition::{Defines, Definitions};
use crate::model::{Mode, Query, QueryExpansion, Ranked};
use crate::retrieve::is_noise_path;
use crate::tokenize::{fold, fold_tokens, tokenize};

/// Archivos de la salida que se analizan como máximo (ver [`files_to_rank`]).
pub const MAX_FILES: usize = 300;
/// Un fragmento más largo que esto se muestra como extracto alrededor de sus coincidencias.
const EXCERPT_OVER: usize = 12;
/// Líneas de contexto del extracto.
const EXCERPT_CONTEXT: u32 = 2;
/// Bono por zona o palabra de `--weight`.
const WEIGHT_ZONE: f32 = 0.15;
const WEIGHT_WORD: f32 = 0.1;
/// Factor de los documentos cuando el patrón pide código.
pub const DOCS_WHEN_CODE: f32 = 0.75;
/// Puntaje de una línea que el motor no ubicó en ningún fragmento, por término que contiene.
const LOOSE_LINE: f32 = 0.15;
/// Tope de ese puntaje.
const LOOSE_MAX: f32 = 0.45;

/// Lo que se sabe de la consulta.
#[derive(Debug, Clone, Default)]
pub struct Intent {
    /// Palabras literales del patrón.
    pub pattern: Vec<String>,
    /// `--words` normalizadas.
    pub words: Vec<String>,
    /// `--weight`: zonas (rutas, globs) y palabras.
    pub zones: Vec<String>,
    /// Regex de cada zona que es un glob (`None` si no lo es o no compila), en el orden de
    /// `zones`: se compila una vez y no por cada ruta.
    zone_globs: Vec<Option<regex::Regex>>,
    pub weight_words: Vec<String>,
    /// El patrón pide código.
    pub code: bool,
    /// Identificadores de `--words` tal como se escribieron (`llama_decode`, `GGML_MAX_DIMS`): el
    /// motor los necesita enteros para el campo de nombre y el bono de definición.
    pub idents: Vec<String>,
    /// Por cada palabra de `--words`: ella, sus sinónimos y las raíces de todos (`decoding` →
    /// `decode`). Decide si un texto tiene relación con lo que se busca.
    forms: Vec<WordForms>,
    /// Declaración del patrón cuando la IA buscó un identificador literal (ver [`Intent::set_exact`]).
    exact: Option<regex::Regex>,
    /// `--words` tal como las escribió la IA, en orden: la consulta del motor semántico.
    pub phrase: String,
    /// Candidatos de similitud alta que se buscan para llenar la etapa alta (`max_candidates`).
    pub fill: usize,
    /// Preferencias de `[search]`: archivos que se rankean, factores de ruido y omisión.
    pub search: crate::config::Search,
}

/// Una palabra de `--words` con lo que también cuenta como ella.
#[derive(Debug, Clone, Default)]
struct WordForms {
    /// La palabra y sus sinónimos.
    texts: Vec<String>,
    /// Raíces (Snowball, inglés y español) de `texts`.
    roots: HashSet<String>,
}

impl WordForms {
    fn new(word: &str, synonyms: &crate::expand::Synonyms) -> Self {
        let mut texts = vec![word.to_owned()];
        texts.extend(synonyms.alternatives(word).into_iter().map(str::to_owned));
        let roots = texts
            .iter()
            .flat_map(|t| crate::expand::stem_keys(t))
            .collect();
        WordForms { texts, roots }
    }

    /// Aparece en los tokens (tal cual, como sinónimo o por raíz) o en la ruta.
    fn found(&self, tokens: &HashSet<String>, token_roots: &HashSet<String>, path: &str) -> bool {
        self.texts.iter().any(|t| tokens.contains(t))
            || self
                .texts
                .iter()
                .any(|t| t.len() >= 3 && path.contains(t.as_str()))
            || !self.roots.is_disjoint(token_roots)
    }
}

/// Tokens y raíces de un texto, para buscar varias palabras sin repetir el trabajo.
/// Cada palabra una sola vez: sacar la raíz es lo que más cuesta en un texto largo.
fn tokens_and_roots(text: &str) -> (HashSet<String>, HashSet<String>) {
    let tokens: HashSet<String> = fold_tokens(text).into_iter().collect();
    let roots = tokens
        .iter()
        .flat_map(|t| crate::expand::stem_keys(t))
        .collect();
    (tokens, roots)
}

impl Intent {
    pub fn new(patterns: &[String], words: &[String], weight: &[String]) -> Self {
        let mut pattern = vec![];
        for p in patterns {
            for w in words::pattern_words(p) {
                if !pattern.contains(&w) {
                    pattern.push(w);
                }
            }
        }
        let (zones, weight_words): (Vec<String>, Vec<String>) =
            weight.iter().cloned().partition(|w| is_zone(w));
        let zones: Vec<String> = zones.iter().map(|z| fold(&z.replace('\\', "/"))).collect();
        let zone_globs = zones
            .iter()
            .map(|z| {
                super::glob::is_glob(z)
                    .then(|| super::glob::to_regex(z, true, true))
                    .flatten()
            })
            .collect();
        let normalized = words::normalize(words);
        let synonyms = crate::expand::Synonyms::new(&normalized, true);
        let forms = normalized
            .iter()
            .map(|w| WordForms::new(w, &synonyms))
            .collect();
        Intent {
            pattern,
            forms,
            exact: None,
            phrase: words.join(" "),
            fill: crate::config::Output::default().max_candidates,
            search: crate::config::Search::default(),
            words: normalized,
            zones,
            zone_globs,
            weight_words: words::normalize(&weight_words),
            code: patterns.iter().any(|p| words::wants_code(p)),
            idents: words
                .iter()
                .flat_map(|w| w.split([' ', ',']))
                .flat_map(words::pattern_words)
                .filter(|w| w.contains('_') || w.chars().skip(1).any(char::is_uppercase))
                .collect(),
        }
    }

    /// La intención con lo de `unicorn.toml` que usa al ordenar: el único punto que copia la
    /// configuración, así cada consulta y cada comando ya corrido ordenan con las mismas reglas.
    pub fn configured(mut self, config: &crate::config::Config) -> Self {
        // el motor semántico busca candidatos altos hasta llenar la etapa alta
        self.fill = config.output.max_candidates;
        self.search = config.search.clone();
        self
    }

    /// El patrón es un identificador completo: su definición se puede proteger del descarte por
    /// `--words`. Una regex o un nombre con otros signos no prueba identidad y no se protege.
    pub fn set_exact(&mut self, name: &str, insensitive: bool) {
        if name.starts_with(|c: char| c == '_' || c.is_alphabetic())
            && name.chars().all(|c| c == '_' || c.is_alphanumeric())
        {
            self.exact = regex::RegexBuilder::new(&crate::definition::pattern(name))
                .case_insensitive(insensitive)
                .build()
                .ok();
        }
    }

    /// `line` declara (con cuerpo o valor) exactamente el identificador buscado.
    pub fn exact_definition(&self, line: &str) -> bool {
        self.exact
            .as_ref()
            .is_some_and(|re| re.is_match(line) && crate::definition::has_body(&[line]))
    }

    /// Texto para el motor: lo que importa para ordenar.
    pub fn query_text(&self) -> String {
        let mut all: Vec<&str> = vec![];
        for w in self
            .idents
            .iter()
            .chain(&self.words)
            .chain(&self.pattern)
            .chain(&self.weight_words)
        {
            if !all.contains(&w.as_str()) {
                all.push(w);
            }
        }
        all.join(" ")
    }

    /// `--words` trae al menos 2 palabras conceptuales (no identificadores ni símbolos): solo
    /// entonces el motor semántico puede sumar; con nombres de código o regex el léxico ya acierta.
    pub fn conceptual(&self) -> bool {
        self.phrase
            .split([' ', ','])
            .filter(|w| {
                w.chars().count() >= 3
                    && w.chars().all(char::is_alphabetic)
                    && !w.chars().skip(1).any(char::is_uppercase)
            })
            .count()
            >= 2
    }

    pub fn has_ranking_words(&self) -> bool {
        !self.words.is_empty() || !self.weight_words.is_empty() || !self.zones.is_empty()
    }

    /// Bono de `--weight` para una ruta y su texto.
    fn weight_bonus(&self, path: &str, text: &str) -> f32 {
        if self.zones.is_empty() && self.weight_words.is_empty() {
            return 0.0;
        }
        let path = fold(path);
        let zone = self
            .zones
            .iter()
            .zip(&self.zone_globs)
            .filter(|(z, glob)| zone_matches(z, glob.as_ref(), &path))
            .count() as f32
            * WEIGHT_ZONE;
        let tokens = fold_tokens(text);
        let word = self
            .weight_words
            .iter()
            .filter(|w| tokens.contains(w) || path.contains(w.as_str()))
            .count() as f32
            * WEIGHT_WORD;
        zone + word
    }

    /// Fracción de `--words` presentes en `text` o en la ruta: tal cual, como sinónimo o por
    /// raíz (`decoding` cuenta como `decode`).
    pub fn coverage(&self, path: &str, text: &str) -> f32 {
        if self.forms.is_empty() {
            return 1.0;
        }
        let (tokens, roots) = tokens_and_roots(text);
        let path = fold(path);
        let found = self
            .forms
            .iter()
            .filter(|f| f.found(&tokens, &roots, &path))
            .count();
        found as f32 / self.forms.len() as f32
    }

    /// Cuánto promete un archivo por su ruta y lo que ya se sabe de su texto: decide quién pasa
    /// cuando un tope no deja entrar a todos. Sin `--words` ni `--weight`, todos prometen igual.
    pub fn promise(&self, path: &str, text: &str) -> u32 {
        if !self.has_ranking_words() {
            return 0;
        }
        ((self.coverage(path, text) + self.weight_bonus(path, text)) * 1000.0) as u32
    }

    /// `text` (o su ruta) comparte algo con lo que se busca: una palabra de `--words` o un
    /// sinónimo o raíz suya, o una zona o palabra de `--weight`. Sin `--words` ni `--weight` no
    /// hay con qué comparar: todo tiene relación.
    pub fn relates(&self, path: &str, text: &str) -> bool {
        if !self.has_ranking_words() {
            return true;
        }
        (!self.forms.is_empty() && self.coverage(path, text) > 0.0)
            || self.weight_bonus(path, text) > 0.0
    }
}

/// `src/` está en la ruta, `*.rs` coincide con el nombre. `glob` es la regex ya compilada de
/// una zona glob.
fn zone_matches(zone: &str, glob: Option<&regex::Regex>, path: &str) -> bool {
    if super::glob::is_glob(zone) {
        let name = path.rsplit('/').next().unwrap_or(path);
        glob.is_some_and(|r| r.is_match(path) || r.is_match(name))
    } else {
        let z = zone.trim_matches('/');
        !z.is_empty()
            && (path.starts_with(&format!("{z}/")) || path.contains(&format!("/{z}/")) || path == z)
    }
}

/// Un grupo de líneas de la salida que se muestra junto: el fragmento del motor que las
/// contiene, o la línea sola.
#[derive(Debug, Clone)]
pub struct Unit {
    pub path: String,
    /// Rango del fragmento (1-based, inclusive).
    pub lines: [u32; 2],
    pub symbol: Option<String>,
    pub score: f32,
    /// Índices de `hits` (coincidencias y contexto) que caen en el fragmento, en orden.
    pub hits: Vec<usize>,
    /// Texto del fragmento por número de línea, si el motor lo dio.
    pub body: Option<Vec<(u32, String)>>,
    /// Cobertura de `--words`.
    pub coverage: f32,
    /// Comparte algo con `--words`/`--weight` (ver [`Intent::relates`]).
    pub related: bool,
}

/// Resultado del análisis de líneas.
#[derive(Debug, Clone, Default)]
pub struct RankedLines {
    /// De mayor a menor relevancia, sin los omitidos.
    pub units: Vec<Unit>,
    /// Candidatos del motor (para `TRY:`).
    pub ranked: Vec<Ranked>,
    /// Archivos omitidos por no tener relación con `--words`/`--weight`.
    pub omitted_files: usize,
    /// Ningún archivo tenía relación (no se omitió nada: la búsqueda fue débil).
    pub nothing_related: bool,
}

/// Desde cuántos archivos sin relación se omiten (con menos, van al final).
pub const OMIT_FROM: usize = 2;

/// Qué archivos se omiten: los que no tienen ninguna relación, si son al menos `omit_from`
/// (por defecto [`OMIT_FROM`]) y queda alguno con relación. Devuelve el conjunto omitido y si
/// nada tenía relación.
pub fn unrelated_files<'a>(
    files: impl IntoIterator<Item = (&'a str, bool)>,
    omit_from: usize,
) -> (HashSet<&'a str>, bool) {
    let mut related: HashSet<&str> = HashSet::new();
    let mut all: HashSet<&str> = HashSet::new();
    for (path, rel) in files {
        all.insert(path);
        if rel {
            related.insert(path);
        }
    }
    if related.is_empty() {
        return (HashSet::new(), !all.is_empty());
    }
    let unrelated: HashSet<&str> = all.into_iter().filter(|p| !related.contains(p)).collect();
    if unrelated.len() < omit_from {
        return (HashSet::new(), false);
    }
    (unrelated, false)
}

/// Lo que devuelve el motor: candidatos y fragmentos de similitud semántica alta.
#[derive(Debug, Clone, Default)]
pub struct Engine {
    pub ranked: Vec<Ranked>,
    /// `(ruta, desde, hasta)` con similitud alta; vacío sin motor semántico.
    pub similar: Vec<(String, u32, u32)>,
}

impl Engine {
    /// Algún fragmento de `path` que se cruza con `lines` tiene similitud alta.
    fn is_similar(&self, path: &str, lines: [u32; 2], cwd: &Path) -> bool {
        let k = key(path, cwd);
        self.similar
            .iter()
            .any(|(p, a, b)| key(p, cwd) == k && *a <= lines[1] && lines[0] <= *b)
    }
}

/// Consulta del motor sobre `files` con el texto de la intención.
fn engine(files: &[String], intent: &Intent, cwd: &Path) -> Engine {
    let text = intent.query_text();
    if text.trim().is_empty() || files.is_empty() {
        return Engine::default();
    }
    let mut q = Query::new(text);
    q.mode = Some(Mode::Text);
    q.paths = files.iter().map(|f| cwd.join(f)).collect::<Vec<PathBuf>>();
    q.expansion = QueryExpansion {
        stem: false,
        synonyms: true,
        prf: false,
    };
    q.index_dir = std::env::var_os("UNICORN_INDEX_DIR").map(PathBuf::from);
    q.limits.min_score = None;
    q.weights = crate::model::Weights {
        test: intent.search.test_weight,
        noise: intent.search.noise_weight,
    };
    // Blink reordena por ventanas, solo si `--words` trae palabras conceptuales y con ellas
    // como consulta
    let options = crate::neural::NeuralOptions {
        lexical_only: !intent.conceptual(),
        semantic_query: Some(intent.phrase.clone()),
        fill: Some(intent.fill),
        ..Default::default()
    };
    let found = match crate::neural::retrieve(&q, &options) {
        Ok(r) => Some(r),
        // índice de otra versión o roto: se lee en directo
        Err(_) if q.use_index => {
            q.use_index = false;
            crate::neural::retrieve(&q, &options).ok()
        }
        Err(_) => None,
    };
    found.map_or_else(Engine::default, |r| Engine {
        ranked: r.ranked,
        similar: r.similar,
    })
}

/// Clave de ruta para cruzar la salida de la herramienta con el motor (relativa a `cwd`).
fn key(path: &str, cwd: &Path) -> String {
    let p = super::found::tidy_path(path, cwd);
    if cfg!(windows) { p.to_lowercase() } else { p }
}

/// Ordena las líneas de `rg`/`grep`/`Select-String` por relevancia.
pub fn rank_lines(hits: &[Hit], intent: &Intent, cwd: &Path) -> RankedLines {
    let files = files_to_rank(hits, intent);
    let found = engine(&files, intent, cwd);
    let query = intent.query_text();
    let (units, first_seen) = build_units(hits, intent, cwd, &found.ranked, &query);
    let units = score_units(units, &first_seen, hits, intent, &found, cwd, &query);
    let (units, omitted_files, nothing_related) = keep_related(units, hits, intent);
    RankedLines {
        units,
        ranked: found.ranked,
        omitted_files,
        nothing_related,
    }
}

/// Los archivos que analiza el motor, en el orden de la herramienta. Si son más que `max_files`,
/// los que más prometen por su ruta y sus líneas: el orden de la herramienta suele ser alfabético
/// y dejaría afuera carpetas enteras.
fn files_to_rank(hits: &[Hit], intent: &Intent) -> Vec<String> {
    let mut files: Vec<String> = vec![];
    let mut found: HashMap<&str, String> = HashMap::new();
    for h in hits {
        let text = found.entry(&h.path).or_insert_with(|| {
            files.push(h.path.clone());
            String::new()
        });
        text.push_str(&h.text);
        text.push('\n');
    }
    if files.len() > intent.search.max_files {
        files.sort_by_cached_key(|f| Reverse(intent.promise(f, &found[f.as_str()])));
        files.truncate(intent.search.max_files);
    }
    files
}

/// Fragmento del motor (o línea suelta) por ruta y rango.
type UnitKey = (String, u32, u32);

/// Agrupa cada línea en el fragmento del motor que la contiene, o en una unidad de una línea;
/// devuelve también en qué posición de la salida apareció cada unidad.
fn build_units(
    hits: &[Hit],
    intent: &Intent,
    cwd: &Path,
    ranked: &[Ranked],
    query: &str,
) -> (BTreeMap<UnitKey, Unit>, HashMap<UnitKey, usize>) {
    let mut by_file: HashMap<String, Vec<&Ranked>> = HashMap::new();
    for r in ranked {
        by_file
            .entry(key(r.candidate.origin.path(), cwd))
            .or_default()
            .push(r);
    }
    let definitions = Definitions::of_query(query);
    let mut units: BTreeMap<UnitKey, Unit> = BTreeMap::new();
    let mut first_seen: HashMap<UnitKey, usize> = HashMap::new();
    let mut keys: HashMap<&str, String> = HashMap::new();
    for (i, h) in hits.iter().enumerate() {
        let k = keys.entry(&h.path).or_insert_with(|| key(&h.path, cwd));
        let fragment = by_file
            .get(k.as_str())
            .and_then(|fragments| best_fragment(fragments, h.line));
        if fragment.is_none() && h.context && join_nearest(&mut units, h, i) {
            continue;
        }
        let [from, to] = fragment.map_or([h.line, h.line], |r| r.candidate.origin.lines());
        let unit_key = (h.path.clone(), from, to);
        first_seen.entry(unit_key.clone()).or_insert(i);
        units
            .entry(unit_key)
            .or_insert_with(|| match fragment {
                Some(r) => fragment_unit(&h.path, r, &definitions, intent),
                None => loose_unit(h, intent),
            })
            .hits
            .push(i);
    }
    (units, first_seen)
}

/// El fragmento que contiene `line`: una definición con nombre (`TTL_SECS`) antes que el
/// encabezado anónimo que la contiene; entre iguales, el de más puntaje.
fn best_fragment<'a>(fragments: &[&'a Ranked], line: u32) -> Option<&'a Ranked> {
    let named = |r: &Ranked| r.candidate.symbol.is_some();
    fragments
        .iter()
        .copied()
        .filter(|r| {
            let [from, to] = r.candidate.origin.lines();
            from <= line && line <= to
        })
        .max_by(|x, y| named(x).cmp(&named(y)).then(x.score.total_cmp(&y.score)))
}

/// Pega una línea de contexto sin fragmento a la unidad más cercana de su archivo, si hay una a
/// 3 líneas o menos.
fn join_nearest(units: &mut BTreeMap<UnitKey, Unit>, h: &Hit, index: usize) -> bool {
    let near = units
        .range_mut((h.path.clone(), 0, 0)..)
        .take_while(|(k, _)| k.0 == h.path)
        .find(|(k, _)| k.1.abs_diff(h.line) <= 3 || k.2.abs_diff(h.line) <= 3);
    let Some((_, unit)) = near else {
        return false;
    };
    unit.hits.push(index);
    unit.lines = [unit.lines[0].min(h.line), unit.lines[1].max(h.line)];
    true
}

/// La unidad de un fragmento del motor, sin coincidencias todavía.
fn fragment_unit(path: &str, r: &Ranked, definitions: &Definitions, intent: &Intent) -> Unit {
    let c = &r.candidate;
    let lines: Vec<&str> = c.content.lines().collect();
    // la IA ya eligió las líneas, así que el bono por definir lo buscado va sin el umbral de
    // relevancia del motor (que lo deja afuera cuando muchas llamadas le ganan a la definición)
    let bonus = match definitions.classify(&lines) {
        Defines::Definition => crate::score::DEFINITION_BONUS,
        Defines::Declaration => crate::score::DECLARATION_BONUS,
        Defines::No => 0.0,
    };
    let [from, to] = c.origin.lines();
    Unit {
        path: path.to_owned(),
        lines: [from, to],
        symbol: c.symbol.clone(),
        score: r.score + (bonus - r.boost).max(0.0),
        hits: vec![],
        body: Some((from..).zip(lines.iter().map(|l| l.to_string())).collect()),
        coverage: intent.coverage(path, &c.content),
        related: true,
    }
}

/// La unidad de una línea que el motor no ubicó: puntúa por los términos que contiene.
fn loose_unit(h: &Hit, intent: &Intent) -> Unit {
    let tokens = fold_tokens(&h.text);
    let present = intent
        .words
        .iter()
        .chain(&intent.pattern)
        .filter(|t| tokens.contains(t))
        .count() as f32;
    Unit {
        path: h.path.clone(),
        lines: [h.line, h.line],
        symbol: None,
        score: (present * LOOSE_LINE).min(LOOSE_MAX),
        hits: vec![],
        body: None,
        coverage: intent.coverage(&h.path, &h.text),
        related: true,
    }
}

/// Puntaje final de cada unidad y orden: con relación primero, después mayor puntaje.
fn score_units(
    units: BTreeMap<UnitKey, Unit>,
    first_seen: &HashMap<UnitKey, usize>,
    hits: &[Hit],
    intent: &Intent,
    found: &Engine,
    cwd: &Path,
    query: &str,
) -> Vec<Unit> {
    let mut units: Vec<(usize, Unit)> = units
        .into_iter()
        .map(|(k, mut u)| {
            let text: String = match &u.body {
                Some(b) => b
                    .iter()
                    .map(|(_, l)| l.as_str())
                    .collect::<Vec<_>>()
                    .join("\n"),
                None => u
                    .hits
                    .iter()
                    .map(|&i| hits[i].text.as_str())
                    .collect::<Vec<_>>()
                    .join("\n"),
            };
            // sin palabras en común, la similitud semántica alta también cuenta como relación
            u.related = intent.relates(&u.path, &text) || found.is_similar(&u.path, u.lines, cwd);
            u.score += intent.weight_bonus(&u.path, &text);
            let matches = u.hits.iter().filter(|&&i| !hits[i].context).count();
            u.score += 0.02 * (matches as f32).ln_1p();
            if intent.code && !crate::chunk::is_code(&u.path) {
                u.score *= intent.search.docs_weight;
            }
            if u.body.is_none() && is_noise_path(&u.path, query) {
                u.score *= intent.search.noise_weight;
            }
            (first_seen[&k], u)
        })
        .collect();
    // con relación primero; después mayor puntaje; a igual puntaje, el orden de la herramienta
    units.sort_by(|(fa, a), (fb, b)| {
        b.related
            .cmp(&a.related)
            .then(b.score.total_cmp(&a.score))
            .then(fa.cmp(fb))
    });
    units.into_iter().map(|(_, u)| u).collect()
}

/// Omite los archivos sin relación, pero rescata la definición exacta que se iba con ellos.
fn keep_related(units: Vec<Unit>, hits: &[Hit], intent: &Intent) -> (Vec<Unit>, usize, bool) {
    // un archivo tiene relación si alguna de sus partes la tiene
    let (omit, nothing_related) = unrelated_files(
        units.iter().map(|u| (u.path.as_str(), u.related)),
        intent.search.omit_unrelated_from,
    );
    let omit: HashSet<String> = omit.into_iter().map(str::to_owned).collect();
    let mut kept = Vec::new();
    let mut rescue = None;
    let mut kept_definition = false;
    for unit in units {
        let exact = unit
            .hits
            .iter()
            .copied()
            .find(|&i| !hits[i].context && intent.exact_definition(&hits[i].text));
        if !omit.contains(&unit.path) {
            kept_definition |= exact.is_some();
            kept.push(unit);
        } else if rescue.is_none()
            && let Some(i) = exact
        {
            let h = &hits[i];
            rescue = Some(Unit {
                lines: [h.line, h.line],
                hits: vec![i],
                symbol: None,
                body: None,
                ..unit
            });
        }
    }
    let mut omitted_files = omit.len();
    // la definición exacta que se iba con un archivo omitido vuelve como una sola línea, detrás
    // del mejor resultado: respeta el ranking sin perder la respuesta a "qué vale X"
    if !kept_definition && let Some(unit) = rescue {
        kept.insert(kept.len().min(1), unit);
        omitted_files -= 1;
    }
    (kept, omitted_files, nothing_related)
}

/// Líneas a mostrar de un fragmento: entero si es corto; si no, la primera (la firma) y
/// las coincidencias con `EXCERPT_CONTEXT` líneas alrededor. `None` entre bloques = `…`.
pub fn excerpt(unit: &Unit, hits: &[Hit]) -> Vec<Option<(u32, String)>> {
    let matched: Vec<u32> = unit
        .hits
        .iter()
        .filter(|&&i| !hits[i].context)
        .map(|&i| hits[i].line)
        .collect();
    let lines: Vec<(u32, String)> = match &unit.body {
        Some(b) => b.clone(),
        None => unit
            .hits
            .iter()
            .map(|&i| (hits[i].line, hits[i].text.clone()))
            .collect(),
    };
    if lines.len() <= EXCERPT_OVER {
        return lines.into_iter().map(Some).collect();
    }
    let keep =
        |n: u32| n == unit.lines[0] || matched.iter().any(|&m| m.abs_diff(n) <= EXCERPT_CONTEXT);
    let mut out = vec![];
    let mut gap = false;
    for (n, l) in lines {
        if keep(n) {
            if gap && !out.is_empty() {
                out.push(None);
            }
            gap = false;
            out.push(Some((n, l)));
        } else {
            gap = true;
        }
    }
    if gap {
        out.push(None);
    }
    out
}

/// Ordena rutas por relevancia del nombre y la ruta (con `--words`/`--weight`); estable.
pub fn rank_paths(paths: &[String], intent: &Intent) -> Vec<usize> {
    let mut order: Vec<usize> = (0..paths.len()).collect();
    if !intent.has_ranking_words() && intent.pattern.is_empty() {
        return order;
    }
    let score = |p: &str| -> f32 {
        let folded = fold(p);
        let name = folded.rsplit('/').next().unwrap_or(&folded);
        let name_tokens = tokenize(name);
        let path_tokens = tokenize(&folded);
        let mut s = 0.0;
        for w in intent.words.iter().chain(&intent.pattern) {
            if name_tokens.contains(w) {
                s += 2.0;
            } else if name.contains(w.as_str()) {
                s += 1.5;
            } else if path_tokens.contains(w) || folded.contains(w.as_str()) {
                s += 1.0;
            }
        }
        s + intent.weight_bonus(p, name) * 10.0
    };
    let scores: Vec<f32> = paths.iter().map(|p| score(p)).collect();
    crate::fuse::sort_by_score(&mut order, &scores);
    order
}

/// Fragmentos del contenido leído que responden a `--words`, por relevancia, con si cada uno
/// tiene relación (palabras, sinónimos, `--weight` o similitud semántica alta).
pub fn rank_content(content: &Content, intent: &Intent, cwd: &Path) -> Vec<(Ranked, bool)> {
    let Some(path) = &content.path else {
        return vec![];
    };
    let from = content.first_line;
    let to = from + content.lines.len().saturating_sub(1) as u32;
    let found = engine(std::slice::from_ref(path), intent, cwd);
    found
        .ranked
        .iter()
        .filter(|r| {
            let [a, b] = r.candidate.origin.lines();
            b >= from && a <= to
        })
        .map(|r| {
            let c = &r.candidate;
            let lines = c.origin.lines();
            let related = intent.relates(c.origin.path(), &c.content)
                || found.is_similar(c.origin.path(), lines, cwd);
            (r.clone(), related)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weight_zones_and_words() {
        let i = Intent::new(&[], &[], &["src/".into(), "*.rs".into(), "Decode".into()]);
        assert_eq!(i.zones, ["src/", "*.rs"]);
        assert_eq!(i.weight_words, ["decode"]);
        assert!(i.weight_bonus("src/a.rs", "fn decode()") > i.weight_bonus("docs/a.md", "x"));
    }

    #[test]
    fn semantics_only_for_conceptual_words() {
        let words = |w: &str| Intent::new(&[], &[w.to_owned()], &[]);
        assert!(words("slot selection similarity").conceptual());
        assert!(words("cómo se borra la caché").conceptual());
        assert!(!words("llama_decode").conceptual());
        assert!(!words("getAvailableSlot n_gpu_layers").conceptual());
        assert!(!words("ttl").conceptual());
        assert!(!Intent::new(&["decode".into()], &[], &[]).conceptual());
    }

    #[test]
    fn high_similarity_counts_as_relation() {
        let found = Engine {
            ranked: vec![],
            similar: vec![("docs/guide.md".into(), 10, 20)],
        };
        let cwd = Path::new("");
        assert!(found.is_similar("docs/guide.md", [15, 15], cwd));
        assert!(!found.is_similar("docs/guide.md", [30, 31], cwd));
        assert!(!found.is_similar("src/a.rs", [15, 15], cwd));
    }

    #[test]
    fn relation_uses_synonyms_roots_and_weight() {
        let i = Intent::new(&[], &["delete".into()], &["cache/".into()]);
        assert!(i.relates("src/a.rs", "fn remove_entry()"));
        assert!(i.relates("src/a.rs", "deleting the old ones"));
        assert!(i.relates("src/cache/x.rs", "fn other()"));
        assert!(!i.relates("src/a.rs", "fn other()"));
        // sin --words ni --weight todo tiene relación
        assert!(Intent::new(&["x".into()], &[], &[]).relates("a.rs", "nothing"));
    }

    #[test]
    fn omission_starts_at_two_and_never_empties_everything() {
        let (omit, none) = unrelated_files([("a", true), ("b", false)], OMIT_FROM);
        assert!(omit.is_empty() && !none);
        let (omit, _) = unrelated_files([("a", true), ("b", false), ("c", false)], OMIT_FROM);
        assert_eq!(omit.len(), 2);
        let (omit, none) = unrelated_files([("a", false), ("b", false), ("c", false)], OMIT_FROM);
        assert!(omit.is_empty() && none);
        // un archivo con alguna parte relacionada no se omite
        let (omit, _) = unrelated_files(
            [("a", false), ("a", true), ("b", false), ("c", false)],
            OMIT_FROM,
        );
        assert!(!omit.contains("a"));
    }

    #[test]
    fn the_configured_intent_carries_the_project_settings() {
        let mut config = crate::config::Config::default();
        config.output.max_candidates = 7;
        config.search.omit_unrelated_from = 5;
        let i = Intent::new(&["x".into()], &[], &[]).configured(&config);
        assert_eq!((i.fill, i.search.omit_unrelated_from), (7, 5));
    }

    #[test]
    fn paths_rank_by_name_then_path() {
        let i = Intent::new(&[], &["explorer".into()], &[]);
        let paths: Vec<String> = ["docs/x.md", "src/explorer/mod.rs", "src/file_explorer.rs"]
            .map(String::from)
            .to_vec();
        let order = rank_paths(&paths, &i);
        assert_eq!(order[0], 2);
        assert_eq!(order[2], 0);
    }
}
