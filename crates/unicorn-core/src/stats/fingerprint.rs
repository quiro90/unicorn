//! Huella de una consulta: hashes de las raíces de sus palabras o, en una lectura, de sus
//! archivos; nunca el texto. Sirve para saber si la siguiente consulta es otro intento de la
//! misma búsqueda.
use std::collections::HashSet;

/// Hashes que se guardan de una consulta.
const FINGERPRINT: usize = 8;

/// Hasta [`FINGERPRINT`] hashes de las raíces de `text`, ordenados. Nunca el texto.
pub fn fingerprint<'a>(texts: impl IntoIterator<Item = &'a str>) -> Vec<u32> {
    let mut roots: HashSet<String> = HashSet::new();
    for t in texts {
        for token in crate::tokenize::fold_tokens(t) {
            if token.chars().count() < 2 || crate::tokenize::is_stopword(&token) {
                continue;
            }
            roots.extend(crate::expand::stem_keys(&token));
        }
    }
    hashed(roots)
}

/// La huella de una lectura: sus rutas (con `/`). Nunca la ruta.
pub(super) fn of_paths(paths: &[String]) -> Vec<u32> {
    hashed(paths.iter().map(|p| p.replace('\\', "/")))
}

/// Hasta [`FINGERPRINT`] hashes de `items`, ordenados y sin repetir.
fn hashed(items: impl IntoIterator<Item = String>) -> Vec<u32> {
    let mut hashes: Vec<u32> = items
        .into_iter()
        .map(|s| xxhash_rust::xxh3::xxh3_64(s.as_bytes()) as u32)
        .collect();
    hashes.sort_unstable();
    hashes.dedup();
    hashes.truncate(FINGERPRINT);
    hashes
}

/// `new` es parecida a `prev` si comparte al menos la mitad de sus raíces. Dos consultas sin
/// palabras también cuentan como parecidas.
pub fn similar(prev: &[u32], new: &[u32]) -> bool {
    if new.is_empty() || prev.is_empty() {
        return new.is_empty() && prev.is_empty();
    }
    let shared = new.iter().filter(|h| prev.contains(h)).count();
    shared * 2 >= new.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn similarity_needs_half_of_the_new_words() {
        assert!(similar(&[1, 2, 3], &[1, 2]));
        assert!(similar(&[1, 2], &[2, 7]));
        assert!(!similar(&[1, 2], &[5, 6, 7]));
        assert!(similar(&[], &[]));
        assert!(!similar(&[], &[1]) && !similar(&[1], &[]));
        // las raíces hacen que una reformulación cuente como parecida
        let a = fingerprint(["decoding batches"]);
        assert!(similar(&a, &fingerprint(["batch decode"])), "{a:?}");
        assert!(!similar(&a, &fingerprint(["parser tokens"])));
        assert!(!a.is_empty() && a.len() <= FINGERPRINT);
    }
}
