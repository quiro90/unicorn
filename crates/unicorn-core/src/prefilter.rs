//! Preselección de archivos por subcadenas (FTS5 trigram del índice).
//!
//! Es un prefiltro de recall total: puede dejar pasar archivos que luego no
//! coinciden, pero nunca descarta uno que el regex de la búsqueda aceptaría.
//! La decisión final la toma siempre el mismo regex sobre el contenido.

/// Longitud mínima (en caracteres) de una subcadena para que el índice trigram la resuelva.
const MIN_LITERAL_CHARS: usize = 3;

/// "Algún grupo se cumple y un grupo se cumple si contiene todas sus subcadenas"
/// (sin distinguir mayúsculas). `None` = no se puede preseleccionar: pasan todos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prefilter {
    groups: Option<Vec<Vec<String>>>,
    stems: Vec<String>,
}

impl Prefilter {
    /// Sin preselección (p. ej. un regex del usuario).
    pub fn all() -> Self {
        Prefilter {
            groups: None,
            stems: vec![],
        }
    }

    /// El archivo contiene alguno de los `terms` como subcadena.
    pub fn any_substring(terms: &[String]) -> Self {
        Self::any_group(terms.iter().map(|t| vec![t.clone()]).collect())
    }

    /// El archivo contiene todas las subcadenas de alguno de los `groups`.
    pub fn any_group(groups: Vec<Vec<String>>) -> Self {
        let mut kept = Vec::with_capacity(groups.len());
        for group in groups {
            // las subcadenas cortas se descartan: el grupo sigue siendo un superset
            let literals: Vec<String> = group
                .iter()
                .map(|l| l.to_lowercase())
                .filter(|l| l.is_ascii() && l.len() >= MIN_LITERAL_CHARS)
                .collect();
            if literals.is_empty() {
                // un grupo que no restringe nada deja pasar todo el corpus
                return Self::all();
            }
            kept.push(literals);
        }
        if kept.is_empty() {
            return Self::all();
        }
        Prefilter {
            groups: Some(kept),
            stems: vec![],
        }
    }

    /// Además, el archivo tiene que contener todas estas subcadenas (`--must`).
    pub fn require_all(mut self, must: &[String]) -> Self {
        let must: Vec<String> = must
            .iter()
            .map(|l| l.to_lowercase())
            .filter(|l| l.is_ascii() && l.len() >= MIN_LITERAL_CHARS)
            .collect();
        if must.is_empty() {
            return self;
        }
        match &mut self.groups {
            Some(groups) => groups
                .iter_mut()
                .for_each(|g| g.extend(must.iter().cloned())),
            None => self.groups = Some(vec![must]),
        }
        // las formas flexionadas no saben de `--must`: sin ellas la preselección es exacta
        self.stems.clear();
        self
    }

    pub(crate) fn with_stems(mut self, stems: Vec<String>) -> Self {
        self.stems = stems;
        self
    }

    pub(crate) fn stem_query(&self) -> Option<String> {
        (!self.stems.is_empty()).then(|| self.stems.join(" OR "))
    }

    /// Consulta FTS5 equivalente; `None` si no hay preselección.
    pub fn fts_query(&self) -> Option<String> {
        let groups = self.groups.as_ref()?;
        let rendered: Vec<String> = groups
            .iter()
            .map(|g| {
                let phrases: Vec<String> = g.iter().map(|l| phrase(l)).collect();
                format!("({})", phrases.join(" AND "))
            })
            .collect();
        Some(rendered.join(" OR "))
    }
}

/// Frase FTS5 entrecomillada (las comillas se duplican).
fn phrase(literal: &str) -> String {
    format!("\"{}\"", literal.replace('"', "\"\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|i| i.to_string()).collect()
    }

    #[test]
    fn terms_become_an_or_of_phrases() {
        let p = Prefilter::any_substring(&s(&["Layer", "opacity"]));
        assert_eq!(
            p.fts_query().as_deref(),
            Some("(\"layer\") OR (\"opacity\")")
        );
    }

    #[test]
    fn must_terms_are_required_in_every_group() {
        let p = Prefilter::any_substring(&s(&["layer", "opacity"])).require_all(&s(&["isBusy"]));
        assert_eq!(
            p.fts_query().as_deref(),
            Some("(\"layer\" AND \"isbusy\") OR (\"opacity\" AND \"isbusy\")")
        );
        assert_eq!(
            Prefilter::all()
                .require_all(&s(&["isBusy"]))
                .fts_query()
                .as_deref(),
            Some("(\"isbusy\")")
        );
    }

    #[test]
    fn groups_require_all_their_words() {
        let p = Prefilter::any_group(vec![s(&["location", "share"]), s(&["poller"])]);
        assert_eq!(
            p.fts_query().as_deref(),
            Some("(\"location\" AND \"share\") OR (\"poller\")")
        );
    }

    #[test]
    fn short_literals_are_dropped_but_a_group_of_only_short_ones_disables_the_filter() {
        let p = Prefilter::any_group(vec![s(&["id", "share"])]);
        assert_eq!(p.fts_query().as_deref(), Some("(\"share\")"));
        assert_eq!(
            Prefilter::any_substring(&s(&["ab", "layer"])),
            Prefilter::all()
        );
        assert_eq!(Prefilter::any_substring(&[]), Prefilter::all());
    }

    #[test]
    fn quotes_are_escaped() {
        let p = Prefilter::any_substring(&s(&["a\"bc"]));
        assert_eq!(p.fts_query().as_deref(), Some("(\"a\"\"bc\")"));
    }
}
