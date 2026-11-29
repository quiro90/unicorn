//! Lector genérico de páginas para `read`: baja una URL con la política de las fuentes web
//! (`robots.txt`, caché, tope de bytes) y la entrega como Markdown si era HTML.
use std::sync::Arc;

use anyhow::{Context, Result};

use super::super::extract::convert;
use super::super::{Client, Document, Opened, Policy, SourceClient, SourcesConfig, Store};
use crate::Origin;

/// Nombre de la fuente con el que se piden y se cachean las páginas.
const NAME: &str = "web";

pub struct WebReader {
    client: SourceClient,
    store: Arc<Store>,
}

impl WebReader {
    pub fn new(store: Arc<Store>, config: &SourcesConfig) -> Self {
        Self::with_client(Client::new(Arc::clone(&store)), store, config)
    }

    /// Lector con un cliente ya armado (las pruebas le dan uno con el loopback permitido).
    pub fn with_client(client: Client, store: Arc<Store>, config: &SourcesConfig) -> Self {
        let client = client.source(NAME, Policy::new(&config.limits));
        Self { client, store }
    }

    /// La página de `url` (sin fragmento). Si no es HTML (texto plano, JSON, Markdown) se
    /// entrega tal cual; si es HTML, como Markdown y vacía cuando no tiene texto que extraer.
    pub fn read(&self, url: &str) -> Result<Opened> {
        let url = url.split('#').next().unwrap_or_default();
        let page = self
            .client
            .get(url)
            .with_context(|| format!("no se pudo leer {url}"))?;
        let (title, content) = convert(page.text(), page.is_html());
        let mut warnings = match page.truncated {
            true => vec![format!("página truncada a {} bytes", page.body.len())],
            false => vec![],
        };
        let origin = Origin::Web {
            source: NAME.to_owned(),
            url: url.to_owned(),
        };
        let document = Document {
            reference: origin.reference(),
            title,
            content,
        };
        let opened = Opened {
            origin,
            document,
            warnings: vec![],
        };
        // lo leído queda indexado para buscarlo después
        if let Err(e) = self.store.index_opened(&opened) {
            warnings.push(format!("no se pudo indexar la página: {e}"));
        }
        Ok(Opened { warnings, ..opened })
    }
}
