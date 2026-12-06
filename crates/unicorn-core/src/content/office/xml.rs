//! XML de los paquetes en streaming. Los eventos llevan el nombre local, sin el prefijo del
//! espacio de nombres: Word escribe `w:p` y ODF `text:p`, y cada lector ya sabe qué formato lee.
use anyhow::Result;
use quick_xml::XmlVersion;
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, events::attributes::Attribute};

pub(super) enum Ev<'a> {
    Open(&'a str, &'a BytesStart<'a>),
    Close(&'a str),
    Text(&'a str),
}

/// Recorre `xml` y llama a `f` por cada apertura, cierre y texto. Un elemento vacío (`<w:tab/>`)
/// llega como apertura y cierre, así los lectores no lo tratan aparte.
pub(super) fn walk(xml: &str, mut f: impl FnMut(Ev<'_>)) -> Result<()> {
    let mut reader = Reader::from_str(xml);
    loop {
        match reader.read_event()? {
            Event::Start(e) => f(Ev::Open(e.local_name().as_ref(), &e)),
            Event::Empty(e) => {
                let name = e.local_name();
                f(Ev::Open(name.as_ref(), &e));
                f(Ev::Close(name.as_ref()));
            }
            Event::End(e) => f(Ev::Close(e.local_name().as_ref())),
            Event::Text(t) => f(Ev::Text(&t.xml10_content())),
            Event::CData(t) => f(Ev::Text(&t.xml10_content())),
            // desde quick-xml 0.38 las entidades (`&amp;`, `&#233;`) llegan aparte del texto
            Event::GeneralRef(r) => {
                let text = match r.resolve_char_ref()? {
                    Some(c) => c.to_string(),
                    None => resolve_predefined_entity(&r.xml10_content())
                        .unwrap_or_default()
                        .to_owned(),
                };
                f(Ev::Text(&text));
            }
            Event::Eof => return Ok(()),
            _ => {}
        }
    }
}

/// Valor del atributo `name`. Sin `:` se compara el nombre local; con `:`, el nombre completo,
/// para distinguir `r:id` de `id` (los dos están en `p:sldId`).
pub(super) fn attr(e: &BytesStart, name: &str) -> Option<String> {
    let qualified = name.contains(':');
    let matches = |a: &Attribute| {
        let key = if qualified {
            a.key.as_ref()
        } else {
            a.key.local_name().into_inner()
        };
        key == name
    };
    e.attributes()
        .flatten()
        .find(matches)
        .and_then(|a| a.normalized_value(XmlVersion::Implicit1_0).ok())
        .map(|v| v.into_owned())
}
