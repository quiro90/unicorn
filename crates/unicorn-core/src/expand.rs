//! Segunda pasada: qué buscar en el resto del repo a partir de los mejores
//! símbolos. Sus llamadores (otros símbolos que los nombran) y los miembros de
//! su familia no tienen por qué contener un término de la consulta.
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

use regex::{Regex, RegexBuilder};
use rust_stemmers::{Algorithm, Stemmer};

use crate::family::split_name;
use crate::model::{Candidate, Ranked};
use crate::prefilter::Prefilter;
use crate::score::{Fields, Term, idf};
use crate::symbol::{identifiers, short_name};
use crate::synonyms::GROUPS;
use crate::tokenize::split_identifier;

const SYNONYM_WEIGHT: f32 = 0.5;
const FEEDBACK_WEIGHT: f32 = 0.3;
const FEEDBACK_TERMS: usize = 8;
const FEEDBACK_SEEDS: usize = 5;

/// Alternativas directas de cada término. Los grupos no se recorren transitivamente.
pub(crate) struct Synonyms<'a>(HashMap<&'a str, BTreeSet<&'static str>>);

impl<'a> Synonyms<'a> {
    pub(crate) fn new(terms: &'a [String], enabled: bool) -> Self {
        let mut by_original = HashMap::new();
        if enabled {
            for term in terms {
                // Coincide por forma exacta o por raíz Snowball (`deleting` → grupo `delete`).
                let roots: Vec<_> = forms(term).collect();
                let alternatives: BTreeSet<_> = GROUPS
                    .iter()
                    .filter(|group| {
                        group.iter().any(|member| {
                            *member == term.as_str()
                                || forms(member).any(|form| roots.contains(&form))
                        })
                    })
                    .flat_map(|group| group.iter().copied())
                    .filter(|alt| !terms.iter().any(|term| term == alt))
                    .collect();
                if !alternatives.is_empty() {
                    by_original.insert(term.as_str(), alternatives);
                }
            }
        }
        Self(by_original)
    }

    pub(crate) fn terms(&self) -> impl Iterator<Item = Term> {
        self.0
            .values()
            .flatten()
            .copied()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(|text| Term {
                text: text.into(),
                weight: SYNONYM_WEIGHT,
            })
    }

    pub(crate) fn coverage(&self, term: &str, fields: &Fields) -> f32 {
        if fields.has_content(term) {
            1.0
        } else if self
            .0
            .get(term)
            .is_some_and(|alternatives| alternatives.iter().any(|alt| fields.has_content(alt)))
        {
            SYNONYM_WEIGHT
        } else {
            0.0
        }
    }
}

static STEMMERS: LazyLock<[Stemmer; 2]> = LazyLock::new(|| {
    [
        Stemmer::create(Algorithm::English),
        Stemmer::create(Algorithm::Spanish),
    ]
});

fn forms(token: &str) -> impl Iterator<Item = (usize, std::borrow::Cow<'_, str>)> {
    let alphabetic = token.chars().all(char::is_alphabetic);
    STEMMERS
        .iter()
        .enumerate()
        .filter(move |_| alphabetic)
        .map(move |(lang, stemmer)| (lang, stemmer.stem(token)))
}

/// Clave ASCII para comparar formas Snowball del mismo idioma en FTS5.
fn stem_key(language: usize, root: &str) -> String {
    format!(
        "s{language}{:016x}",
        xxhash_rust::xxh3::xxh3_64(root.as_bytes())
    )
}

pub(crate) fn stem_keys(token: &str) -> impl Iterator<Item = String> {
    forms(token).map(|(lang, root)| stem_key(lang, &root))
}

#[derive(Default)]
pub(crate) struct Stems<'a>([HashMap<String, Vec<&'a str>>; 2]);

impl<'a> Stems<'a> {
    pub(crate) fn new(terms: &'a [String]) -> Self {
        let mut stems = Self::default();
        for term in terms {
            for (lang, root) in forms(term) {
                stems.0[lang]
                    .entry(root.into_owned())
                    .or_default()
                    .push(term);
            }
        }
        stems
    }

    pub(crate) fn keys(&self) -> Vec<String> {
        self.0
            .iter()
            .enumerate()
            .flat_map(|(lang, roots)| roots.keys().map(move |root| stem_key(lang, root)))
            .collect()
    }

    fn targets<'b, 'c>(
        &'b self,
        token: &'c str,
    ) -> impl Iterator<Item = (std::borrow::Cow<'c, str>, &'b [&'a str])> {
        forms(token).filter_map(move |(lang, root)| {
            let terms = self.0[lang].get(root.as_ref())?;
            Some((root, terms.as_slice()))
        })
    }

    pub(crate) fn matches(&self, token: &str) -> bool {
        self.targets(token).next().is_some()
    }

    /// Conserva los tokens originales y añade coincidencias morfológicas para puntuar la consulta.
    pub(crate) fn add_matches(&self, tokens: &mut Vec<String>, used: &mut BTreeSet<String>) {
        let mut aliases = Vec::new();
        let mut matched = BTreeSet::new();
        for token in tokens.iter() {
            for (_, terms) in self.targets(token) {
                for &term in terms.iter().filter(|&&term| term != token) {
                    matched.insert(term);
                    // Se informa la variante hallada en el documento, no la raíz interna.
                    used.insert(token.clone());
                }
            }
            aliases.extend(matched.iter().map(|&term| term.to_owned()));
            matched.clear();
        }
        tokens.extend(aliases);
    }
}

/// TF·IDF sobre los cinco mejores fragmentos, con más peso para nombre y firma.
pub(crate) fn feedback<'a>(
    docs: impl Iterator<Item = &'a Fields> + Clone,
    terms: &[Term],
) -> Vec<Term> {
    let excluded: HashSet<_> = terms.iter().map(|term| term.text.as_str()).collect();
    let mut frequencies = HashMap::new();
    for fields in docs.clone().take(FEEDBACK_SEEDS) {
        for (tokens, weight) in [
            (&fields.name, 2),
            (&fields.signature, 2),
            (&fields.doc, 1),
            (&fields.body, 1),
        ] {
            for token in tokens
                .iter()
                .filter(|token| !excluded.contains(token.as_str()))
            {
                *frequencies.entry(token.as_str()).or_insert(0) += weight;
            }
        }
    }
    let mut documents = 0;
    let mut containing = HashMap::new();
    for fields in docs {
        documents += 1;
        let present: HashSet<_> = [&fields.name, &fields.signature, &fields.doc, &fields.body]
            .into_iter()
            .flatten()
            .map(String::as_str)
            .filter(|token| frequencies.contains_key(token))
            .collect();
        for token in present {
            *containing.entry(token).or_insert(0) += 1;
        }
    }
    let mut scored: Vec<_> = frequencies
        .into_iter()
        .map(|(token, tf)| (token, tf as f32 * idf(documents as f32, containing[token])))
        .collect();
    scored.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    scored
        .into_iter()
        .take(FEEDBACK_TERMS)
        .map(|(text, _)| Term {
            text: text.to_owned(),
            weight: FEEDBACK_WEIGHT,
        })
        .collect()
}

/// Mejores símbolos que guían la segunda pasada.
const SEED_COUNT: usize = 5;
/// Un nombre de una sola palabra se cita en cualquier parte: no sirve para buscar llamadores.
const MIN_NAME_WORDS: usize = 2;

/// Qué se busca: nombres de los símbolos semilla y raíces de sus familias.
pub struct Expansion {
    /// Preselecciona los archivos que mencionan algún nombre o raíz.
    pub matcher: Regex,
    /// Subcadenas que todo archivo del `matcher` contiene (preselección del índice).
    pub prefilter: Prefilter,
    names: HashSet<String>,
    root_keys: HashSet<String>,
}

impl Expansion {
    /// Plan a partir de los candidatos léxicos (por score descendente) y los términos de la
    /// consulta; `None` si no hay qué buscar. Una raíz que ya contiene un término de la consulta
    /// no se busca: la primera pasada ya recogió todos los archivos que la mencionan.
    pub fn plan(ranked: &[Ranked], query_terms: &[String]) -> Option<Expansion> {
        let mut names = HashSet::new();
        let mut root_keys = HashSet::new();
        let mut alternatives: Vec<String> = Vec::new();
        let mut literals: Vec<Vec<String>> = Vec::new();
        let seeds = ranked
            .iter()
            .filter_map(|r| r.candidate.symbol.as_deref())
            .take(SEED_COUNT);
        for symbol in seeds {
            let name = short_name(symbol);
            if split_identifier(name).len() >= MIN_NAME_WORDS && names.insert(name.to_string()) {
                alternatives.push(format!(r"\b{}\b", regex::escape(name)));
                literals.push(vec![name.to_string()]);
            }
            let Some(parts) = split_name(name) else {
                continue;
            };
            let seen_by_first_pass = parts.root_words.iter().any(|w| query_terms.contains(w));
            if !seen_by_first_pass && root_keys.insert(parts.root_key) {
                alternatives.push(parts.root_words.join("_?"));
                literals.push(parts.root_words.clone());
            }
        }
        if alternatives.is_empty() {
            return None;
        }
        let matcher = RegexBuilder::new(&alternatives.join("|"))
            .case_insensitive(true)
            .build()
            .ok()?;
        Some(Expansion {
            matcher,
            prefilter: Prefilter::any_group(literals),
            names,
            root_keys,
        })
    }

    /// El candidato es un miembro de una familia semilla o cita un símbolo semilla.
    pub fn accepts(&self, c: &Candidate) -> bool {
        let family_member = c
            .symbol
            .as_deref()
            .and_then(|s| split_name(short_name(s)))
            .is_some_and(|p| self.root_keys.contains(&p.root_key));
        family_member
            || identifiers(&c.content)
                .iter()
                .any(|id| self.names.contains(*id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Origin, Relevance};

    fn ranked(symbol: &str) -> Ranked {
        Ranked {
            candidate: Candidate {
                origin: Origin::local("a.cs", 1, 1),
                content: String::new(),
                symbol: Some(symbol.into()),
                kind: Some("class".into()),
                matches: vec![],
                signature: None,
                name_match: false,
                decl_line: 1,
                members: vec![],
            },
            score: 0.5,
            relevance: Relevance::Medium,
            present: vec![],
            via_family: false,
            boost: 0.0,
        }
    }

    fn terms(words: &[&str]) -> Vec<String> {
        words.iter().map(|w| w.to_string()).collect()
    }

    #[test]
    fn a_root_already_named_by_the_query_is_not_searched_again() {
        let seeds = [ranked("UpdateLocationShareService")];
        let plan = Expansion::plan(&seeds, &terms(&["location", "expire"])).unwrap();
        // solo queda el nombre del símbolo (llamadores): la raíz ya la cubrió la primera pasada
        assert!(plan.matcher.is_match("new UpdateLocationShareService()"));
        assert!(!plan.matcher.is_match("class StopLocationShareService"));
    }

    fn candidate(symbol: Option<&str>, content: &str) -> Candidate {
        let mut c = ranked("x").candidate;
        c.symbol = symbol.map(String::from);
        c.content = content.into();
        c
    }

    #[test]
    fn matcher_finds_names_and_family_roots_in_any_casing() {
        let plan =
            Expansion::plan(&[ranked("UpdateLocationShareService")], &terms(&["update"])).unwrap();
        for text in [
            "class StopLocationShareService",
            "let location_share = 1;",
            "new UpdateLocationShareService()",
        ] {
            assert!(plan.matcher.is_match(text), "{text}");
        }
        assert!(!plan.matcher.is_match("class Unrelated"));
    }

    #[test]
    fn accepts_family_members_and_callers_only() {
        let plan =
            Expansion::plan(&[ranked("UpdateLocationShareService")], &terms(&["update"])).unwrap();
        assert!(plan.accepts(&candidate(Some("StopLocationShareService"), "")));
        assert!(plan.accepts(&candidate(
            Some("Caller.Run"),
            "new UpdateLocationShareService()"
        )));
        assert!(!plan.accepts(&candidate(Some("RegisterDeviceService"), "")));
        assert!(!plan.accepts(&candidate(None, "location share notes")));
    }

    fn owned(words: &[&str]) -> Vec<String> {
        terms(words)
    }

    #[test]
    fn synonyms_match_exact_words_and_inflected_forms() {
        let exact = owned(&["delete"]);
        let alts: Vec<_> = Synonyms::new(&exact, true)
            .terms()
            .map(|t| t.text)
            .collect();
        assert!(alts.contains(&"purge".to_string()), "{alts:?}");
        assert!(!alts.contains(&"delete".to_string()));
        assert!(alts.iter().all(|a| a != "timeout"));

        let inflected = owned(&["deleting"]);
        let alts: Vec<_> = Synonyms::new(&inflected, true)
            .terms()
            .map(|t| t.text)
            .collect();
        assert!(alts.contains(&"remove".to_string()), "{alts:?}");

        assert_eq!(Synonyms::new(&exact, false).terms().count(), 0);
        assert!(
            Synonyms::new(&exact, true)
                .terms()
                .all(|t| t.weight == SYNONYM_WEIGHT)
        );
    }

    #[test]
    fn synonym_coverage_is_partial() {
        let query = owned(&["delete"]);
        let synonyms = Synonyms::new(&query, true);
        let doc = |body: &[&str]| Fields {
            body: owned(body),
            ..Fields::default()
        };
        assert_eq!(synonyms.coverage("delete", &doc(&["delete"])), 1.0);
        assert_eq!(
            synonyms.coverage("delete", &doc(&["purge"])),
            SYNONYM_WEIGHT
        );
        assert_eq!(synonyms.coverage("delete", &doc(&["other"])), 0.0);
    }

    #[test]
    fn stems_match_english_and_spanish_inflections() {
        let query = owned(&["expired", "sesiones"]);
        let stems = Stems::new(&query);
        assert!(stems.matches("expires"));
        assert!(stems.matches("sesión") || stems.matches("sesion"));
        assert!(!stems.matches("location"));
        // números y mezclas no se derivan
        assert!(!stems.matches("404"));
        assert!(!stems.keys().is_empty());
    }

    #[test]
    fn stem_matches_add_query_terms_and_report_document_variants() {
        let query = owned(&["expired"]);
        let stems = Stems::new(&query);
        let mut tokens = owned(&["token", "expires"]);
        let mut used = BTreeSet::new();
        stems.add_matches(&mut tokens, &mut used);
        assert_eq!(tokens, owned(&["token", "expires", "expired"]));
        assert_eq!(used.into_iter().collect::<Vec<_>>(), owned(&["expires"]));
    }

    #[test]
    fn feedback_picks_frequent_terms_outside_the_query() {
        let query = [Term {
            text: "share".into(),
            weight: 1.0,
        }];
        let doc = |name: &[&str], body: &[&str]| Fields {
            name: owned(name),
            body: owned(body),
            ..Fields::default()
        };
        let docs = [
            doc(&["location", "share"], &["share", "expire", "ttl"]),
            doc(&["location"], &["expire", "share"]),
            doc(&[], &["unrelated"]),
        ];
        let picked = feedback(docs.iter(), &query);
        let texts: Vec<_> = picked.iter().map(|t| t.text.as_str()).collect();
        assert!(!texts.contains(&"share"));
        assert_eq!(texts.first(), Some(&"location"), "{texts:?}");
        assert!(texts.contains(&"expire"));
        assert!(picked.len() <= FEEDBACK_TERMS);
        assert!(picked.iter().all(|t| t.weight == FEEDBACK_WEIGHT));
    }

    #[test]
    fn nothing_to_search_without_specific_symbols() {
        assert!(Expansion::plan(&[ranked("Get")], &[]).is_none());
        assert!(Expansion::plan(&[], &[]).is_none());
    }
}
