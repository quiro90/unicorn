//! Esquema de contenedores: cuando el cuerpo de una clase, struct o impl no
//! cabe, se entrega su firma y la lista de sus miembros (firma y líneas) en
//! lugar de un cuerpo truncado.
use crate::model::{Candidate, Fragment, SchemaMember};

/// El cuerpo del contenedor sigue después de lo que trae el candidato
/// (el último miembro termina más abajo): quedó recortado por el tope de líneas.
pub fn body_is_cut(c: &Candidate) -> bool {
    c.members.last().is_some_and(|m| m.lines[1] > c.end_line())
}

/// Miembros del candidato como esquema; los `keep` primeros.
fn schema_members(c: &Candidate, keep: usize) -> Vec<SchemaMember> {
    c.members
        .iter()
        .take(keep)
        .map(|m| SchemaMember {
            signature: m.signature.clone(),
            lines: m.lines,
            fragment: None,
            symbol: m.symbol.clone(),
        })
        .collect()
}

/// `base` como fragmento de esquema con los `keep` primeros miembros: sin
/// contenido, con la firma del contenedor, y `truncated` si faltan miembros.
pub fn schema_fragment(base: Fragment, c: &Candidate, keep: usize) -> Fragment {
    Fragment {
        content: None,
        truncated: keep < c.members.len(),
        show_sig: c.signature.is_some(),
        schema: Some(schema_members(c, keep)),
        ..base
    }
}

/// Enlaza cada miembro del esquema con el fragmento entregado que es ese miembro.
pub fn link_members(frags: &mut [Fragment]) {
    let delivered: Vec<(String, Option<String>)> = frags
        .iter()
        .map(|f| (f.origin.path().to_owned(), f.symbol.clone()))
        .collect();
    for f in frags.iter_mut() {
        let path = f.origin.path().to_owned();
        for member in f.schema.iter_mut().flatten() {
            member.fragment = delivered
                .iter()
                .position(|(p, s)| *p == path && s.as_deref() == Some(member.symbol.as_str()))
                .map(|i| i + 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Member, Origin, Relevance};

    fn member(symbol: &str, a: u32, b: u32) -> Member {
        Member {
            symbol: symbol.into(),
            signature: format!("fn {symbol}()"),
            lines: [a, b],
        }
    }

    fn container(end_line: u32) -> Candidate {
        Candidate {
            origin: Origin::local("a.rs", 1, end_line),
            content: "impl Poller {".into(),
            symbol: Some("Poller".into()),
            kind: Some("impl".into()),
            matches: vec![],
            signature: Some("impl Poller".into()),
            name_match: true,
            decl_line: 1,
            members: vec![
                member("Poller::start", 2, 9),
                member("Poller::poll", 10, 60),
            ],
        }
    }

    fn fragment(c: &Candidate, symbol: &str) -> Fragment {
        Fragment {
            origin: c.origin.clone(),
            symbol: Some(symbol.into()),
            kind: None,
            score: 0.9,
            relevance: Relevance::High,
            matches: vec![],
            truncated: false,
            content: Some("body".into()),
            signature: None,
            refs: vec![],
            name_match: false,
            show_sig: false,
            schema: None,
            excerpts: None,
            hits: vec![],
        }
    }

    #[test]
    fn body_is_cut_when_a_member_ends_after_the_fragment() {
        assert!(body_is_cut(&container(30)));
        assert!(!body_is_cut(&container(60)));
        let mut leaf = container(30);
        leaf.members.clear();
        assert!(!body_is_cut(&leaf));
    }

    #[test]
    fn schema_replaces_the_content_and_flags_missing_members() {
        let c = container(30);
        let full = schema_fragment(fragment(&c, "Poller"), &c, 2);
        assert!(full.content.is_none() && !full.truncated && full.show_sig);
        assert_eq!(full.schema.as_ref().unwrap().len(), 2);
        let partial = schema_fragment(fragment(&c, "Poller"), &c, 1);
        assert!(partial.truncated);
        assert_eq!(partial.schema.as_ref().unwrap()[0].lines, [2, 9]);
    }

    #[test]
    fn members_link_to_the_fragments_that_are_them() {
        let c = container(30);
        let schema = schema_fragment(fragment(&c, "Poller"), &c, 2);
        let mut poll = fragment(&c, "Poller::poll");
        poll.schema = None;
        let mut frags = vec![schema, poll];
        link_members(&mut frags);
        let links: Vec<Option<usize>> = frags[0]
            .schema
            .iter()
            .flatten()
            .map(|m| m.fragment)
            .collect();
        assert_eq!(links, vec![None, Some(2)]);
    }
}
