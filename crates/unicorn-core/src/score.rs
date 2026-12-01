//! Clasificación: score absoluto (0..1) sobre los fragmentos candidatos.
//!
//! Formula final y constantes (calibradas con `unicorn eval`, ver los pasos 07b y 08):
//!
//! ```text
//! base  = W_COVERAGE * coverage + W_BM25F * (bm25f / bm25f_max)
//!       + NAME_BONUS * min(1, términos en nombre o firma del símbolo / 3)
//!       + PATH_BONUS * [término en la ruta]
//! score = min(1, base) * TEST_PENALTY (tests) * NOISE_PENALTY (ruido)
//! ```
//!
//! - `coverage`: suma de la IDF de los términos de la consulta presentes en el
//!   fragmento / suma de la IDF de todos los términos de la consulta. Los
//!   términos raros pesan más y los que no aparecen en ningún candidato (IDF
//!   máxima) hunden la cobertura: así una búsqueda sin sentido nunca puntúa alto.
//! - `bm25f`: BM25 por campos (nombre, firma, documentación, cuerpo y ruta, cada
//!   uno con su peso); solo desempata dentro de la misma cobertura.
//! - Relevancia sobre el score absoluto: `high >= 0.75`, `medium >= 0.5`.
use std::collections::HashMap;

use crate::expand::Synonyms;

/// Saturación de la frecuencia de término.
pub const K1: f32 = 1.2;
/// Normalización por longitud de cada campo.
pub const B: f32 = 0.75;
/// Peso de BM25F en el campo del nombre cualificado del símbolo (la señal más fuerte).
pub const FIELD_WEIGHT_NAME: f32 = 3.0;
/// Peso de BM25F en la firma (primera línea de la declaración).
pub const FIELD_WEIGHT_SIGNATURE: f32 = 2.0;
/// Peso de BM25F en el comentario de documentación pegado a la definición.
pub const FIELD_WEIGHT_DOC: f32 = 1.5;
/// Peso de BM25F en el resto del contenido (referencia = 1).
pub const FIELD_WEIGHT_BODY: f32 = 1.0;
/// Peso de BM25F en la ruta del archivo (contexto débil).
pub const FIELD_WEIGHT_PATH: f32 = 0.5;
/// Peso de la cobertura ponderada por IDF.
pub const W_COVERAGE: f32 = 0.70;
/// Peso del BM25F normalizado (solo desempate; máx. 0.15).
pub const W_BM25F: f32 = 0.15;
/// Término de la consulta en el nombre o la firma del símbolo.
pub const NAME_BONUS: f32 = 0.15;
/// Término de la consulta en la ruta.
pub const PATH_BONUS: f32 = 0.05;
/// Bono del fragmento que define un identificador de la consulta (con cuerpo o valor), si ya
/// es de relevancia media: lo pone por delante de sus usos, que comparten los mismos términos.
pub const DEFINITION_BONUS: f32 = 0.3;
/// Bono de la sola declaración (prototipo de un header): detrás de la definición.
pub const DECLARATION_BONUS: f32 = 0.1;
/// Multiplicador para código de tests (salvo que la consulta hable de tests).
pub const TEST_PENALTY: f32 = 0.6;
/// Multiplicador para ruido: generado, vendorizado, lockfiles, `.claude/`, `.agents/`.
pub const NOISE_PENALTY: f32 = 0.5;
/// Factor de los candidatos de una ruta de `--prefer` (solo reordena: nadie sale). Medido en
/// A-controles (1.25, 1.5, 2.0): 2.0 sube más decisivas a visible.
pub const PREFER_BOOST: f32 = 2.0;
/// Lo más que un preferido puede quedar por encima del mejor score sin boost.
pub const PREFER_MARGIN: f32 = 0.01;
/// Peso de los identificadores que agrega `--near` (como un sinónimo lejano).
pub const NEAR_WEIGHT: f32 = 0.3;

const FIELD_COUNT: usize = 5;
/// Pesos en el orden de [`Fields::slices`].
const FIELD_WEIGHTS: [f32; FIELD_COUNT] = [
    FIELD_WEIGHT_NAME,
    FIELD_WEIGHT_SIGNATURE,
    FIELD_WEIGHT_DOC,
    FIELD_WEIGHT_BODY,
    FIELD_WEIGHT_PATH,
];
/// Campos de contenido (todos salvo la ruta) dentro de [`Fields::slices`].
const CONTENT_FIELDS: usize = 4;

/// Término de la consulta con su peso (1.0 consulta, 0.3 `--context`).
#[derive(Debug, Clone, PartialEq)]
pub struct Term {
    pub text: String,
    pub weight: f32,
}

/// Tokens de un fragmento separados por campo (BM25F). En archivos sin
/// tree-sitter `name`, `signature` y `doc` quedan vacíos.
#[derive(Debug, Clone, Default)]
pub struct Fields {
    pub name: Vec<String>,
    pub signature: Vec<String>,
    pub doc: Vec<String>,
    pub body: Vec<String>,
    pub path: Vec<String>,
}

impl Fields {
    /// Campos en el orden de [`FIELD_WEIGHTS`].
    fn slices(&self) -> [&[String]; FIELD_COUNT] {
        [
            &self.name,
            &self.signature,
            &self.doc,
            &self.body,
            &self.path,
        ]
    }

    /// El término aparece en el contenido del fragmento (la ruta no cuenta).
    /// Tokens de contenido (nombre, firma, doc y cuerpo; sin la ruta).
    pub fn content_slices(&self) -> [&[String]; CONTENT_FIELDS] {
        [&self.name, &self.signature, &self.doc, &self.body]
    }

    pub fn has_content(&self, term: &str) -> bool {
        self.slices()[..CONTENT_FIELDS]
            .iter()
            .any(|field| field.iter().any(|t| t == term))
    }

    /// Cuántos de los `terms` están en el nombre o en la firma del símbolo.
    pub fn count_in_name_or_signature(&self, terms: &[String]) -> usize {
        let hit = |t: &String| self.name.contains(t) || self.signature.contains(t);
        terms.iter().filter(|t| hit(t)).count()
    }
}

/// Señales por documento (fragmento) sobre el conjunto de candidatos.
#[derive(Debug, Clone, Default)]
pub struct Analysis {
    /// BM25F bruto de cada documento.
    pub bm25f: Vec<f32>,
    /// Cobertura ponderada por IDF de cada documento (solo términos de peso 1).
    pub coverage: Vec<f32>,
}

type TermFrequencies<'a> = HashMap<&'a str, usize>;

fn term_frequencies(tokens: &[String]) -> TermFrequencies<'_> {
    let mut tf = HashMap::new();
    for t in tokens {
        *tf.entry(t.as_str()).or_insert(0) += 1;
    }
    tf
}

/// Longitud media de cada campo (mínimo 1 para no dividir por cero).
fn average_lengths(docs: &[&Fields]) -> [f32; FIELD_COUNT] {
    let mut avg = [0.0f32; FIELD_COUNT];
    for d in docs {
        for (a, field) in avg.iter_mut().zip(d.slices()) {
            *a += field.len() as f32;
        }
    }
    avg.map(|total| (total / docs.len() as f32).max(1.0))
}

/// IDF de BM25 con `N` documentos y `df` documentos con el término.
pub(crate) fn idf(n: f32, df: usize) -> f32 {
    (1.0 + (n - df as f32 + 0.5) / (df as f32 + 0.5)).ln()
}

/// BM25F de un documento: la frecuencia de cada campo se normaliza por su
/// longitud, se pondera y se suma antes de saturar.
fn bm25f(
    doc: &Fields,
    tfs: &[TermFrequencies],
    avg: &[f32; FIELD_COUNT],
    terms: &[Term],
    idfs: &[f32],
) -> f32 {
    let slices = doc.slices();
    terms
        .iter()
        .zip(idfs)
        .map(|(term, idf)| {
            let weighted_tf: f32 = (0..FIELD_COUNT)
                .map(|f| {
                    let tf = *tfs[f].get(term.text.as_str()).unwrap_or(&0) as f32;
                    let norm = 1.0 - B + B * slices[f].len() as f32 / avg[f];
                    FIELD_WEIGHTS[f] * tf / norm
                })
                .sum();
            term.weight * idf * weighted_tf / (K1 + weighted_tf)
        })
        .sum()
}

/// BM25F y cobertura de cada documento. `idf = ln(1 + (N - df + 0.5) / (df + 0.5))`,
/// con `df` contado sobre el contenido.
pub fn analyze(docs: &[&Fields], terms: &[Term]) -> Analysis {
    analyze_expanded(docs, terms, &Synonyms::new(&[], false))
}

pub(crate) fn analyze_expanded(
    docs: &[&Fields],
    terms: &[Term],
    synonyms: &Synonyms<'_>,
) -> Analysis {
    if docs.is_empty() {
        return Analysis::default();
    }
    let n = docs.len() as f32;
    let avg = average_lengths(docs);
    let idfs: Vec<f32> = terms
        .iter()
        .map(|t| idf(n, docs.iter().filter(|d| d.has_content(&t.text)).count()))
        .collect();
    let idf_main: f32 = terms
        .iter()
        .zip(&idfs)
        .filter(|(t, _)| t.weight >= 1.0)
        .map(|(_, i)| i)
        .sum();
    let mut analysis = Analysis::default();
    for doc in docs {
        let tfs = doc.slices().map(term_frequencies);
        analysis.bm25f.push(bm25f(doc, &tfs, &avg, terms, &idfs));
        let present: f32 = terms
            .iter()
            .zip(&idfs)
            .filter(|(t, _)| t.weight >= 1.0)
            .map(|(term, idf)| idf * synonyms.coverage(&term.text, doc))
            .sum();
        analysis.coverage.push(if idf_main > 0.0 {
            present / idf_main
        } else {
            0.0
        });
    }
    analysis
}

/// Algún término principal (peso 1) aparece en los tokens de la ruta.
pub fn path_hit(path_tokens: &[String], terms: &[Term]) -> bool {
    terms
        .iter()
        .filter(|t| t.weight >= 1.0)
        .any(|t| path_tokens.contains(&t.text))
}

/// Combinación final en `0..=1` (sin penalizaciones multiplicativas).
pub fn combine(coverage: f32, bm25f: f32, bm25f_max: f32, name_frac: f32, path_hit: bool) -> f32 {
    let ratio = if bm25f_max > 0.0 {
        bm25f / bm25f_max
    } else {
        0.0
    };
    let mut s = W_COVERAGE * coverage + W_BM25F * ratio;
    s += NAME_BONUS * name_frac.clamp(0.0, 1.0);
    if path_hit {
        s += PATH_BONUS;
    }
    s.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toks(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }
    fn t(s: &str, w: f32) -> Term {
        Term {
            text: s.into(),
            weight: w,
        }
    }
    fn body(s: &str) -> Fields {
        Fields {
            body: toks(s),
            ..Fields::default()
        }
    }
    fn run(docs: &[Fields], terms: &[Term]) -> Analysis {
        analyze(&docs.iter().collect::<Vec<_>>(), terms)
    }

    #[test]
    fn rarer_and_more_frequent_scores_higher() {
        let docs = [
            body("layer opacity opacity set"),
            body("layer render draw"),
            body("render draw flush"),
        ];
        let a = run(&docs, &[t("layer", 1.0), t("opacity", 1.0)]);
        let s = &a.bm25f;
        assert!(s[0] > s[1] && s[1] > s[2]);
        assert_eq!(s[2], 0.0);
    }

    #[test]
    fn idf_is_positive_even_if_term_in_all_docs() {
        let a = run(&[body("a1 b"), body("a1 c")], &[t("a1", 1.0)]);
        assert!(a.bm25f.iter().all(|x| *x > 0.0));
    }

    #[test]
    fn context_terms_weigh_less() {
        let docs = [body("alpha"), body("beta"), body("gamma")];
        let a = run(&docs, &[t("alpha", 1.0), t("beta", 0.3)]);
        assert!(a.bm25f[0] > a.bm25f[1] && a.bm25f[1] > 0.0);
    }

    #[test]
    fn field_weights_rank_name_over_signature_doc_body_and_path() {
        // misma longitud en todos: solo cambia el campo que contiene `target`
        let hit = |f: fn(&mut Fields, Vec<String>)| {
            let mut fields = body("filler filler filler filler");
            f(&mut fields, toks("target"));
            fields
        };
        let in_body = body("target filler filler filler");
        let docs = [
            hit(|f, v| f.name = v),
            hit(|f, v| f.signature = v),
            hit(|f, v| f.doc = v),
            in_body,
            hit(|f, v| f.path = v),
        ];
        let a = run(&docs, &[t("target", 1.0)]);
        assert!(a.bm25f.windows(2).all(|w| w[0] > w[1]), "{:?}", a.bm25f);
    }

    #[test]
    fn path_tokens_add_bm25f_but_not_coverage() {
        let only_path = Fields {
            path: toks("target"),
            ..body("other")
        };
        let docs = [only_path, body("target")];
        let a = run(&docs, &[t("target", 1.0)]);
        assert!(a.bm25f[0] > 0.0);
        assert_eq!(a.coverage[0], 0.0);
        assert!(a.coverage[1] > 0.0);
    }

    #[test]
    fn length_normalization_favors_the_shorter_field() {
        let docs = [body("target"), body("target a b c d e f g h")];
        let a = run(&docs, &[t("target", 1.0)]);
        assert!(a.bm25f[0] > a.bm25f[1]);
    }

    #[test]
    fn coverage_is_idf_weighted_and_ignores_context() {
        // `rare` está en 1 doc, `common` en 3: la cobertura pesa más el raro
        let docs = [body("rare x"), body("common x"), body("common y")];
        let terms = [t("rare", 1.0), t("common", 1.0), t("extra", 0.3)];
        let a = run(&docs, &terms);
        assert!(a.coverage[0] > a.coverage[1], "{:?}", a.coverage);
        assert!(a.coverage.iter().all(|c| *c < 1.0));
        let a = run(&[body("rare common")], &terms);
        assert!((a.coverage[0] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn missing_terms_sink_coverage_and_score() {
        let docs = [body("invoice total"), body("invoice line")];
        let terms = [t("zebra", 1.0), t("quantum", 1.0), t("invoice", 1.0)];
        let a = run(&docs, &terms);
        assert!(a.coverage[0] < 0.3, "{:?}", a.coverage);
        let s = combine(a.coverage[0], a.bm25f[0], a.bm25f[0], 0.0, false);
        assert!(s < 0.5, "{s}");
    }

    #[test]
    fn has_content_ignores_the_path() {
        let f = Fields {
            name: toks("layer"),
            path: toks("only_path"),
            ..Fields::default()
        };
        assert!(f.has_content("layer"));
        assert!(!f.has_content("only_path"));
    }

    #[test]
    fn name_or_signature_hits_are_counted_once_per_term() {
        let f = Fields {
            name: toks("set opacity"),
            signature: toks("opacity f32"),
            ..Fields::default()
        };
        let terms = toks("opacity set zebra");
        assert_eq!(f.count_in_name_or_signature(&terms), 2);
    }

    #[test]
    fn combine_formula_and_clamp() {
        let full = combine(1.0, 2.0, 2.0, 1.0, true);
        assert_eq!(full, 1.0);
        let base = combine(0.5, 1.0, 2.0, 0.0, false);
        assert!((base - (W_COVERAGE * 0.5 + W_BM25F * 0.5)).abs() < 1e-6);
        assert!((combine(0.5, 1.0, 2.0, 1.0, false) - base - NAME_BONUS).abs() < 1e-6);
        assert!((combine(0.5, 1.0, 2.0, 0.0, true) - base - PATH_BONUS).abs() < 1e-6);
        assert_eq!(combine(0.0, 0.0, 0.0, 0.0, false), 0.0);
    }

    #[test]
    fn bm25f_only_breaks_ties() {
        const { assert!(W_BM25F <= 0.15) };
        let lo = combine(0.6, 0.0, 1.0, 0.0, false);
        let hi = combine(0.6, 1.0, 1.0, 0.0, false);
        let more_cov = combine(0.9, 0.0, 1.0, 0.0, false);
        assert!(hi > lo && more_cov > hi);
    }

    #[test]
    fn path_hit_on_term_in_path() {
        assert!(path_hit(&toks("src layer rs"), &[t("layer", 1.0)]));
        assert!(!path_hit(&toks("src main"), &[t("layer", 1.0)]));
        assert!(!path_hit(&toks("src layer"), &[t("layer", 0.3)]));
    }
}
