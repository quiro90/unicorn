//! Extractor liviano de HTML a Markdown para `read`.
//!
//! Quita el ruido de la página (scripts, menús, pies, formularios, imágenes), se queda con el
//! bloque principal (`main`, `article` o el de más texto) y lo escribe como Markdown:
//! título, encabezados, párrafos, listas, tablas simples y bloques de código. No ejecuta
//! JavaScript: si una página se arma en el navegador, se usan los datos que trae embebidos
//! (`ld+json`, `__NEXT_DATA__`) y, como último recurso, su descripción (`og:description`).
use crate::tokenize::squeeze;
use std::fmt::Write;
use std::sync::LazyLock;

use scraper::{ElementRef, Html, Node, Selector};

/// Etiquetas que no aportan contenido: se descartan con todo lo que contienen.
const NOISE: [&str; 13] = [
    "script", "style", "nav", "header", "footer", "aside", "form", "img", "svg", "iframe",
    "noscript", "template", "head",
];

/// Contenedores que separan bloques de texto (el resto de las etiquetas es texto en línea).
const BLOCKS: [&str; 13] = [
    "div", "section", "article", "main", "body", "figure", "details", "dl", "li", "tbody", "thead",
    "tfoot", "center",
];

/// Contenedores cuyo `id` es otra ancla de su primer título (`<section id="section-10.2.3">`
/// alrededor de `<h4 id="name-retry-after">`, como en los RFC).
const SECTION_TAGS: [&str; 3] = ["section", "article", "div"];

/// Con menos palabras que estas, lo que quedó no es una página: casi seguro la armaba JavaScript.
const MIN_WORDS: usize = 30;

/// Sin `main` ni `article`, se desciende al hijo que tiene al menos esta fracción (en décimos)
/// del texto: es el bloque principal envuelto en contenedores de maquetación.
const DOMINANT_TENTHS: usize = 6;

macro_rules! selectors {
    ($($name:ident = $css:literal;)*) => {
        $(static $name: LazyLock<Selector> =
            LazyLock::new(|| Selector::parse($css).expect("selector válido"));)*
    };
}

selectors! {
    MAIN = "main";
    ARTICLE = "article";
    BODY = "body";
    TITLE = "title";
    FIRST_HEADING = "h1";
    CODE = "code";
    ROWS = "tr";
    MEDIA = "img, picture, svg, video, canvas";
    LINKS = "a[href]";
    PRE = "pre";
    LD_JSON = r#"script[type="application/ld+json"]"#;
    NEXT_DATA = "script#__NEXT_DATA__";
    DESCRIPTION = r#"meta[property="og:description"], meta[name="description"]"#;
}

/// Campos de `ld+json` con el texto de la página, de más completo a menos.
const LD_TEXT: [&str; 3] = ["articleBody", "text", "description"];
/// Un texto de `__NEXT_DATA__` con menos palabras que estas es una etiqueta o un id, no contenido.
const NEXT_MIN_WORDS: usize = 12;

/// Página convertida a Markdown.
#[derive(Debug, Default)]
pub(crate) struct Extracted {
    pub title: Option<String>,
    /// Vacío si la página quedó casi sin texto (ver [`MIN_WORDS`]).
    pub markdown: String,
    /// Imágenes, videos y gráficos del bloque principal (se omiten).
    pub images: usize,
    /// Enlaces de la página: `(texto, href)` tal como están (relativos o absolutos).
    pub links: Vec<(String, String)>,
    /// `id` de los títulos: `(texto del título, id)`.
    pub anchors: Vec<(String, String)>,
}

/// Título, texto, imágenes omitidas y enlaces de una página: Markdown si `html` (vacío si no
/// tiene texto que extraer) y, si no, el texto tal cual (texto plano, JSON, Markdown). Quien
/// llama decide si es HTML por el `Content-Type`.
pub(crate) fn convert(text: String, html: bool) -> Extracted {
    if !html {
        return Extracted {
            markdown: text,
            ..Extracted::default()
        };
    }
    extract(&text)
}

fn extract(html: &str) -> Extracted {
    let doc = Html::parse_document(html);
    let title = page_title(&doc);
    let mut md = Markdown::default();
    let mut images = 0;
    if let Some(block) = main_block(&doc) {
        md = markdown_of(block, false);
        // un documento de texto plano envuelto en HTML (los RFC viejos): todo en `pre`, sin
        // prosa; leído como código, la reducción lo omitiría entero
        if !md.prose && has_pre(block) {
            md = markdown_of(block, true);
        }
        images = block.select(&MEDIA).count();
    }
    let links = doc
        .select(&LINKS)
        .filter_map(|a| {
            let href = a.value().attr("href")?.trim().to_owned();
            let text = squeeze(&a.text().collect::<String>());
            (!text.is_empty() && !href.is_empty()).then_some((text, href))
        })
        .collect();
    let mut body = md.out.trim_end().to_owned();
    if body.split_whitespace().count() < MIN_WORDS {
        // armada con JavaScript: los datos que la página trae embebidos
        body = embedded(&doc);
    }
    let markdown = match (body.split_whitespace().count() >= MIN_WORDS, &title) {
        (false, _) => String::new(),
        // el título de la página entra como encabezado si el cuerpo no trae el suyo
        (true, Some(title)) if !body.lines().any(|l| l.starts_with("# ")) => {
            format!("# {title}\n\n{body}")
        }
        (true, _) => body,
    };
    Extracted {
        title,
        markdown,
        images,
        links,
        anchors: md.anchors,
    }
}

/// El texto que una página armada con JavaScript trae en sus datos: `ld+json` (el cuerpo del
/// artículo), los textos largos de `__NEXT_DATA__` o, si no hay nada, su descripción.
fn embedded(doc: &Html) -> String {
    let json = |sel: &Selector| -> Vec<serde_json::Value> {
        doc.select(sel)
            .filter_map(|s| serde_json::from_str(&s.text().collect::<String>()).ok())
            .collect()
    };
    let mut paragraphs: Vec<String> = vec![];
    for value in json(&LD_JSON) {
        for field in LD_TEXT {
            let mut found = vec![];
            strings_named(&value, field, &mut found);
            if !found.is_empty() {
                paragraphs.extend(found);
                break;
            }
        }
    }
    if paragraphs.is_empty() {
        for value in json(&NEXT_DATA) {
            long_strings(&value, &mut paragraphs);
        }
    }
    if paragraphs.is_empty()
        && let Some(d) = doc
            .select(&DESCRIPTION)
            .find_map(|m| m.value().attr("content"))
    {
        paragraphs.push(d.to_owned());
    }
    let mut out = Markdown::default();
    for p in paragraphs {
        // a veces el texto es HTML (el cuerpo de un CMS): se convierte igual que la página
        if p.contains("</p>") || p.contains("<br") {
            let fragment = Html::parse_fragment(&p);
            blocks(fragment.root_element(), &mut out);
            out.flush();
        } else {
            out.emit(&squeeze(&p));
        }
    }
    out.out.trim_end().to_owned()
}

/// Los textos de los campos `name` en cualquier nivel de `value`.
fn strings_named(value: &serde_json::Value, name: &str, out: &mut Vec<String>) {
    match value {
        serde_json::Value::Object(map) => {
            for (k, v) in map {
                match v {
                    serde_json::Value::String(s) if k == name && !s.trim().is_empty() => {
                        out.push(s.clone());
                    }
                    _ => strings_named(v, name, out),
                }
            }
        }
        serde_json::Value::Array(items) => items.iter().for_each(|v| strings_named(v, name, out)),
        _ => {}
    }
}

/// Los textos largos (prosa, no ids ni URLs) en cualquier nivel de `value`, en orden.
fn long_strings(value: &serde_json::Value, out: &mut Vec<String>) {
    match value {
        serde_json::Value::String(s)
            if s.split_whitespace().count() >= NEXT_MIN_WORDS && !s.starts_with("http") =>
        {
            if !out.contains(s) {
                out.push(s.clone());
            }
        }
        serde_json::Value::Object(map) => map.values().for_each(|v| long_strings(v, out)),
        serde_json::Value::Array(items) => items.iter().for_each(|v| long_strings(v, out)),
        _ => {}
    }
}

/// `<title>` o, sin él, el primer `h1`.
fn page_title(doc: &Html) -> Option<String> {
    [&TITLE, &FIRST_HEADING]
        .into_iter()
        .filter_map(|sel| doc.select(sel).next())
        .map(text_of)
        .find(|title| !title.is_empty())
}

/// El bloque con el contenido: el `main` o el `article` con más texto o, sin ellos, el bloque
/// más denso del `body`.
fn main_block(doc: &Html) -> Option<ElementRef<'_>> {
    [&MAIN, &ARTICLE]
        .into_iter()
        .find_map(|sel| doc.select(sel).max_by_key(|el| text_len(*el)))
        .or_else(|| doc.select(&BODY).next().map(densest))
}

/// Desciende mientras un solo hijo concentre la mayor parte del texto.
fn densest(mut el: ElementRef<'_>) -> ElementRef<'_> {
    loop {
        let total = text_len(el);
        let heaviest = el
            .child_elements()
            .filter(|child| !is_noise(*child))
            .max_by_key(|child| text_len(*child));
        match heaviest {
            Some(child) if text_len(child) * 10 >= total * DOMINANT_TENTHS => el = child,
            _ => return el,
        }
    }
}

/// Largo del texto visible (sin el ruido) bajo `el`.
fn text_len(el: ElementRef<'_>) -> usize {
    el.children()
        .map(|node| match node.value() {
            Node::Text(text) => text.trim().len(),
            Node::Element(_) => ElementRef::wrap(node)
                .filter(|child| !is_noise(*child))
                .map_or(0, text_len),
            _ => 0,
        })
        .sum()
}

fn is_noise(el: ElementRef<'_>) -> bool {
    NOISE.contains(&el.value().name())
}

/// El Markdown de un bloque; con `pre_as_text`, sus `pre` como párrafos.
fn markdown_of(block: ElementRef<'_>, pre_as_text: bool) -> Markdown {
    let mut md = Markdown {
        pre_as_text,
        ..Markdown::default()
    };
    // `densest` puede bajar hasta el `pre` mismo cuando es todo lo que hay
    if is_pre(block) {
        element(block, &mut md);
    } else {
        blocks(block, &mut md);
    }
    md.flush();
    md
}

fn is_pre(el: ElementRef<'_>) -> bool {
    el.value().name() == "pre"
}

/// `el` es un `pre` o tiene alguno adentro.
fn has_pre(el: ElementRef<'_>) -> bool {
    is_pre(el) || el.select(&PRE).next().is_some()
}

/// Salida en construcción: bloques ya escritos y el texto en línea que aún no se cerró.
#[derive(Default)]
struct Markdown {
    out: String,
    run: String,
    anchors: Vec<(String, String)>,
    /// `id` de contenedores abiertos que esperan su primer título ([`SECTION_TAGS`]).
    waiting: Vec<String>,
    /// Salió prosa (párrafos, listas, tablas, citas o texto suelto), no solo títulos y `pre`.
    prose: bool,
    /// Los `pre` van como párrafos: la página es texto plano envuelto en HTML.
    pre_as_text: bool,
}

impl Markdown {
    /// Cierra el texto en línea pendiente como un párrafo.
    fn flush(&mut self) {
        let text = squeeze(&std::mem::take(&mut self.run));
        self.prose |= !text.is_empty();
        self.push(&text);
    }

    /// Cierra lo pendiente y agrega un bloque.
    fn emit(&mut self, block: &str) {
        self.flush();
        self.push(block);
    }

    /// Como [`Markdown::emit`], para un bloque de prosa.
    fn emit_prose(&mut self, block: &str) {
        self.emit(block);
        self.prose |= !block.is_empty();
    }

    /// Las anclas de un título: su `id` y los de los contenedores que lo esperaban.
    fn anchor(&mut self, title: &str, own: Option<String>) {
        for id in own.into_iter().chain(self.waiting.drain(..)) {
            self.anchors.push((title.to_owned(), id));
        }
    }

    fn push(&mut self, block: &str) {
        if !block.is_empty() {
            self.out.push_str(block);
            self.out.push_str("\n\n");
        }
    }
}

/// Recorre los hijos de un contenedor: el texto suelto se acumula y cada etiqueta decide.
fn blocks(el: ElementRef<'_>, md: &mut Markdown) {
    for node in el.children() {
        match node.value() {
            Node::Text(text) => md.run.push_str(text),
            Node::Element(_) => {
                if let Some(child) = ElementRef::wrap(node) {
                    element(child, md);
                }
            }
            _ => {}
        }
    }
}

fn element(el: ElementRef<'_>, md: &mut Markdown) {
    let name = el.value().name();
    match name {
        _ if is_noise(el) => {}
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
            let level = usize::from(name.as_bytes()[1] - b'0');
            let text = text_of(el);
            if !text.is_empty() {
                md.anchor(&text, heading_id(el));
                md.emit(&format!("{} {text}", "#".repeat(level)));
            }
        }
        "p" | "dt" | "dd" | "figcaption" | "summary" | "address" => md.emit_prose(&text_of(el)),
        "pre" if md.pre_as_text => {
            for paragraph in text_paragraphs(el) {
                md.emit_prose(&paragraph);
            }
        }
        "pre" => md.emit(&fence(el)),
        "ul" | "ol" => {
            let mut list = String::new();
            list_items(el, 0, &mut list);
            md.emit_prose(list.trim_end());
        }
        "table" => md.emit_prose(&table(el)),
        "blockquote" => md.emit_prose(&quote(el)),
        // un contenedor que no es de bloque pero trae un `pre` (pestañas de código de
        // GeeksforGeeks: `<gfg-panel><code><div><pre>`): se recorre como bloque, para que el
        // código no quede aplastado en una línea
        _ if BLOCKS.contains(&name) || el.select(&PRE).next().is_some() => {
            let waiting = md.waiting.len();
            if let Some(id) = el.value().id().filter(|_| SECTION_TAGS.contains(&name)) {
                md.waiting.push(id.to_owned());
            }
            md.flush();
            blocks(el, md);
            md.flush();
            // un contenedor sin título no le presta su `id` al título que sigue afuera
            md.waiting.truncate(waiting);
        }
        _ => inline_element(el, &mut md.run),
    }
}

/// El `id` de un título: el suyo o el de un elemento adentro (Wikipedia lo pone en un `span`).
fn heading_id(el: ElementRef<'_>) -> Option<String> {
    std::iter::once(el)
        .chain(el.descendants().filter_map(ElementRef::wrap))
        .find_map(|e| e.value().id())
        .map(str::to_owned)
}

/// Texto en línea de `el`, con los espacios colapsados.
fn text_of(el: ElementRef<'_>) -> String {
    let mut text = String::new();
    inline_children(el, &mut text);
    squeeze(&text)
}

fn inline_children(el: ElementRef<'_>, out: &mut String) {
    for node in el.children() {
        match node.value() {
            Node::Text(text) => out.push_str(text),
            Node::Element(_) => {
                if let Some(child) = ElementRef::wrap(node) {
                    inline_element(child, out);
                }
            }
            _ => {}
        }
    }
}

/// Las sublistas de un elemento van aparte (ver `list_items`); el código en línea, entre comillas.
fn inline_element(el: ElementRef<'_>, out: &mut String) {
    match el.value().name() {
        _ if is_noise(el) => {}
        "ul" | "ol" => {}
        "br" => out.push(' '),
        "code" => {
            out.push('`');
            inline_children(el, out);
            out.push('`');
        }
        _ => inline_children(el, out),
    }
}

/// Un elemento por línea, con sangría de dos espacios por nivel de anidación.
fn list_items(list: ElementRef<'_>, depth: usize, out: &mut String) {
    let ordered = list.value().name() == "ol";
    let items = list.child_elements().filter(|c| c.value().name() == "li");
    for (i, item) in items.enumerate() {
        let text = text_of(item);
        if !text.is_empty() {
            let marker = if ordered {
                format!("{}.", i + 1)
            } else {
                "-".to_owned()
            };
            let _ = writeln!(out, "{}{marker} {text}", "  ".repeat(depth));
        }
        for sub in item
            .child_elements()
            .filter(|c| matches!(c.value().name(), "ul" | "ol"))
        {
            list_items(sub, depth + 1, out);
        }
    }
}

/// Tabla simple: la primera fila es el encabezado.
fn table(el: ElementRef<'_>) -> String {
    let rows: Vec<Vec<String>> = el
        .select(&ROWS)
        .map(|row| {
            row.child_elements()
                .filter(|c| matches!(c.value().name(), "td" | "th"))
                .map(|cell| text_of(cell).replace('|', "\\|"))
                .collect::<Vec<_>>()
        })
        .filter(|cells| !cells.is_empty())
        .collect();
    let Some(head) = rows.first() else {
        return String::new();
    };
    let line = |cells: &[String]| format!("| {} |", cells.join(" | "));
    let mut lines = vec![line(head), format!("|{}", " --- |".repeat(head.len()))];
    lines.extend(rows[1..].iter().map(|cells| line(cells)));
    lines.join("\n")
}

/// Bloque de código: texto tal cual, con el lenguaje de `class="language-x"` si lo tiene.
fn fence(el: ElementRef<'_>) -> String {
    let code: String = el.text().collect();
    // la clase puede estar en el `code` de adentro o en uno que envuelve al `pre`
    let language = el
        .select(&CODE)
        .chain(el.ancestors().filter_map(ElementRef::wrap))
        .filter_map(|code| code.value().attr("class"))
        .find(|classes| classes.contains("language-") || classes.contains("lang-"))
        .and_then(|classes| {
            classes
                .split_whitespace()
                .find_map(|c| c.strip_prefix("language-").or(c.strip_prefix("lang-")))
        })
        .unwrap_or_default();
    format!("```{language}\n{}\n```", code.trim_matches('\n'))
}

/// El texto de un `pre` en párrafos (cortados por líneas en blanco), con los espacios
/// colapsados.
fn text_paragraphs(el: ElementRef<'_>) -> Vec<String> {
    let text: String = el.text().collect();
    let mut paragraphs = vec![];
    let mut current = String::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            paragraphs.push(squeeze(&std::mem::take(&mut current)));
        } else {
            current.push_str(line);
            current.push('\n');
        }
    }
    paragraphs.push(squeeze(&current));
    paragraphs.retain(|p| !p.is_empty());
    paragraphs
}

fn quote(el: ElementRef<'_>) -> String {
    let mut inner = Markdown::default();
    blocks(el, &mut inner);
    inner.flush();
    inner
        .out
        .trim_end()
        .lines()
        .map(|line| format!("> {line}").trim_end().to_owned())
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(body: &str) -> String {
        format!("<!doctype html><html><head><title>Guía</title></head><body>{body}</body></html>")
    }

    /// Texto de relleno para pasar el mínimo de palabras.
    fn filler() -> String {
        "palabra ".repeat(MIN_WORDS)
    }

    #[test]
    fn noise_is_dropped_and_the_structure_is_kept() {
        let html = page(&format!(
            "<nav>Inicio Contacto</nav><script>var x = 1;</script>\
             <main><h2>Tokens</h2><p>Un <b>token</b> de <code>acceso</code>.</p>\
             <ul><li>uno<ul><li>anidado</li></ul></li><li>dos</li></ul>\
             <pre><code class=\"language-rust\">fn main() {{\n    run();\n}}</code></pre>\
             <p>{}</p></main><footer>Pie</footer>",
            filler()
        ));
        let md = extract(&html).markdown;
        assert!(
            md.starts_with("# Guía\n\n## Tokens\n\nUn token de `acceso`."),
            "{md}"
        );
        assert!(md.contains("- uno\n  - anidado\n- dos"), "{md}");
        assert!(
            md.contains("```rust\nfn main() {\n    run();\n}\n```"),
            "{md}"
        );
        for noise in ["Inicio", "var x", "Pie"] {
            assert!(!md.contains(noise), "{noise}: {md}");
        }
    }

    #[test]
    fn tables_become_markdown_rows() {
        let html = page(&format!(
            "<main><table><tr><th>Campo</th><th>Tipo</th></tr>\
             <tr><td>a|b</td><td>texto</td></tr></table><p>{}</p></main>",
            filler()
        ));
        let md = extract(&html).markdown;
        assert!(
            md.contains("| Campo | Tipo |\n| --- | --- |\n| a\\|b | texto |"),
            "{md}"
        );
    }

    #[test]
    fn without_main_the_densest_block_wins() {
        let html = page(&format!(
            "<div><div class=\"menu\"><a>Enlace</a></div>\
             <div class=\"content\"><p>{}</p></div></div>",
            filler()
        ));
        let md = extract(&html).markdown;
        assert!(md.contains("palabra"), "{md}");
        assert!(!md.contains("Enlace"), "{md}");
    }

    #[test]
    fn a_page_with_almost_no_text_is_empty() {
        let html = page("<div id=\"root\"></div><script>render()</script><p>Cargando</p>");
        let page = extract(&html);
        assert_eq!(page.title.as_deref(), Some("Guía"));
        assert!(page.markdown.is_empty());
    }

    #[test]
    fn only_declared_html_is_extracted() {
        let page = "<html><body><main><h1>Hola</h1></main></body></html>".to_owned();
        let plain = convert(page.clone(), false);
        assert_eq!((plain.title, plain.markdown), (None, page));
    }

    const ARTICLE: &str = include_str!("../../tests/fixtures/read/article.html");
    const SPA: &str = include_str!("../../tests/fixtures/read/spa.html");

    /// El artículo con relleno hasta unos 150 KB: apéndices de texto y scripts grandes.
    fn big_article() -> String {
        let filler: String = (0..400)
            .map(|i| {
                format!(
                    "<h2>Appendix {i}</h2><p>{}</p><script>var blob{i} = \"{}\";</script>",
                    "Archived release notes cover unrelated housekeeping. ".repeat(4),
                    "x".repeat(150)
                )
            })
            .collect();
        ARTICLE.replace("<!--FILLER-->", &filler)
    }

    #[test]
    fn a_big_article_keeps_only_its_text() {
        let html = big_article();
        assert!(html.len() > 150_000, "{}", html.len());
        let page = extract(&html);
        assert_eq!(page.title.as_deref(), Some("Platform guide"));
        let md = page.markdown;
        assert!(
            md.starts_with(
                "# Platform guide

This guide explains"
            ),
            "{md}"
        );
        assert!(
            md.contains(
                "### OAuth tokens

The OAuth token endpoint"
            ),
            "{md}"
        );
        assert!(
            md.contains(
                "```bash
curl -X POST"
            ),
            "{md}"
        );
        assert!(
            md.contains(
                "| Token | Lifetime |
| --- | --- |
| access | one hour |"
            ),
            "{md}"
        );
        assert!(md.contains("- Health checks run every ten seconds"), "{md}");
        for noise in [
            "<script",
            "SCRIPT_MARKER",
            "SITELOGO",
            "MENUPRICING",
            "SIDEBARRELATED",
            "NEWSLETTERFORM",
            "FOOTERLEGAL",
            "blob1",
        ] {
            assert!(!md.contains(noise), "{noise}");
        }
    }

    #[test]
    fn a_single_page_app_shell_is_empty() {
        let page = extract(SPA);
        assert_eq!(page.title.as_deref(), Some("Dashboard"));
        assert!(page.markdown.is_empty());
    }

    #[test]
    fn a_page_built_with_javascript_uses_its_embedded_data() {
        let words = "The release adds speculative decoding with a draft model that proposes tokens";
        let next = format!(
            r#"<html><head><title>News</title></head><body><div id="root"></div>
            <script id="__NEXT_DATA__" type="application/json">{{"props":{{"pageProps":{{
            "id":"a1b2","url":"https://x.dev/n","body":"{words} and the target verifies them in a single pass. {words} once more."}}}}}}</script>
            </body></html>"#
        );
        let md = extract(&next).markdown;
        assert!(md.starts_with("# News"), "{md}");
        assert!(md.contains("target verifies them"), "{md}");
        assert!(
            !md.contains("a1b2") && !md.contains("https://x.dev"),
            "{md}"
        );
        // ld+json: el cuerpo del artículo, que puede venir en HTML
        let ld = format!(
            r#"<html><head><title>Post</title><script type="application/ld+json">
            {{"@type":"NewsArticle","description":"short","articleBody":"<p>{words}.</p><p>{words} too.</p><p>{words} again.</p>"}}
            </script></head><body><div id="app"></div></body></html>"#
        );
        let md = extract(&ld).markdown;
        assert!(md.contains("again."), "{md}");
        assert!(!md.contains("short"), "{md}");
        assert!(!md.contains("<p>"), "{md}");
        // sin datos, la descripción (si alcanza el mínimo de palabras)
        let og = format!(
            r#"<html><head><title>App</title><meta property="og:description" content="{words}, {words}, a long enough description of the whole page."></head><body></body></html>"#
        );
        assert!(extract(&og).markdown.contains("long enough description"));
    }

    #[test]
    fn code_inside_unknown_containers_keeps_its_lines() {
        let body = format!(
            r#"<main><p>{}</p><gfg-tabs><gfg-tab>Python</gfg-tab><gfg-panel>
            <code class="language-python3"><div class=highlight><pre><span>a</span> = [2, 3]
<span>res</span> = [v ** 2 for v in a]
</pre></div></code></gfg-panel></gfg-tabs></main>"#,
            filler()
        );
        let md = extract(&page(&body)).markdown;
        assert!(
            md.contains("```python3\na = [2, 3]\nres = [v ** 2 for v in a]\n```"),
            "{md}"
        );
    }

    #[test]
    fn headings_keep_their_ids_as_anchors() {
        let body = format!(
            r#"<main><h2 id="install">Install</h2><p>{0}</p><h2><span id="Usage_notes">Usage notes</span></h2><p>{0}</p></main>"#,
            filler()
        );
        let anchors = extract(&page(&body)).anchors;
        assert_eq!(
            anchors,
            [
                ("Install".to_owned(), "install".to_owned()),
                ("Usage notes".to_owned(), "Usage_notes".to_owned())
            ]
        );
    }

    #[test]
    fn a_section_id_is_another_anchor_of_its_first_heading() {
        let body = format!(
            r#"<main><section id="section-1.2"><h3 id="name-x">X</h3><p>{0}</p></section><div id="aside"><p>{0}</p></div><h2>Later</h2><p>{0}</p></main>"#,
            filler()
        );
        let anchors = extract(&page(&body)).anchors;
        // el `div` sin título no le presta su `id` a «Later»
        assert_eq!(
            anchors,
            [
                ("X".to_owned(), "name-x".to_owned()),
                ("X".to_owned(), "section-1.2".to_owned())
            ]
        );
    }

    #[test]
    fn a_page_of_preformatted_text_reads_as_paragraphs() {
        let text = format!(
            "RFC 6585   Additional Status Codes\n\n   4.  429 Too Many Requests\n   {}\n\n   The response MAY include a Retry-After header.\n",
            filler()
        );
        let only_pre = extract(&page(&format!("<pre>{text}</pre>"))).markdown;
        assert!(!only_pre.contains("```"), "{only_pre}");
        assert!(
            only_pre.contains("\n\n4. 429 Too Many Requests palabra"),
            "{only_pre}"
        );
        assert!(only_pre.contains("The response MAY include a Retry-After header."));
        // con prosa alrededor, un `pre` sigue siendo código
        let mixed = extract(&page(&format!(
            "<main><p>{}</p><pre>fn main() {{}}</pre></main>",
            filler()
        )))
        .markdown;
        assert!(mixed.contains("```\nfn main() {}\n```"), "{mixed}");
    }
}
