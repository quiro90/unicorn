# 04 · Documentos por URL en `unicorn web`

## Resultado

`unicorn web https://…/informe.docx "pregunta"` y `unicorn curl URL.xlsx` devuelven los pasajes que responden, en vez de descargar el archivo. El camino es el de una página: conversor del paso 02, `Doc::from_markdown`, `distill`.

## Prerrequisito

Del paso 02: `content::office::to_markdown(kind, bytes) -> Result<Converted{markdown, summary}>`, que no conoce rutas ni red.

## Decisiones locales

- La rama va en `sources/web/reader.rs:38 WebReader::read`, entre `client.get` y `extract::convert`. Se elige por `content_type` (los MIME de OOXML y ODF) o, si falta, por la extensión de la URL. Sale como `Document{content: markdown, anchors: []}`.
- `sources/guard.rs:115 is_textual` / `Page::ensure_textual` (`net.rs:632`) admiten esos MIME. `page.text()` no se aplica a esos bytes.
- **Truncado:** `read_raw` corta en `limits.page_bytes`, y un zip cortado no se abre. Si el cuerpo llegó al tope, la respuesta es un error claro (`document larger than page limit`) y se ofrece la descarga como hoy. No se sube el tope global.
- `run/web/mod.rs::DOWNLOAD_EXTS` deja de incluir `docx`, `xlsx` y `pptx`. `odt`, `ods` y `odp` no estaban, así que no hay que quitarlos. Los comprimidos siguen siendo descargas.

## Tareas

- [x] Rama de documentos en `WebReader::read`, más la admisión de los MIME en `guard`/`ensure_textual`.
- [x] Sacar `docx`, `xlsx` y `pptx` de `DOWNLOAD_EXTS`; revisar `online.rs:413`, que filtra resultados de búsqueda con `looks_like_download`.
- [x] Error claro si el documento supera el tope de página.
- [x] Tests con servidor en `127.0.0.1` (feature `test-loopback`): un docx servido con su MIME devuelve el pasaje que responde; uno sin MIME, por la extensión; uno truncado da el error.
- [x] Docs: `fuentes.md` (documentos por URL) y `reduccion.md` (la línea «un formato nuevo solo necesita su extractor» pasa a nombrar los formatos que existen).

## Aceptación y verificación

- Tests de arriba con la verificación de Rust de AGENTS.md. Ninguna prueba toca la red real.

## Resultado de la aplicación (2026-12-06)

- `office::Kind::from_mime` y `Kind::of_response(mime, url)`: el MIME manda; si falta o es `application/octet-stream`, decide la extensión de la URL.
- `sources/net.rs`:
  - `Page::ensure_textual(url)` admite documentos;
  - `to_utf8` no transcodifica los MIME de OOXML, que dicen `xml` pero son un zip.
- `sources/web/reader.rs::office_document` va antes de `page.text()`: si el cuerpo llegó cortado, da error con la sugerencia `curl -o`; si no, Markdown con el aviso `converted from …` y el camino normal de `Document` → `distill`.
- `run/web/mod.rs::DOWNLOAD_EXTS` ya no incluye `docx`, `xlsx` ni `pptx`.
- **Checks:**
  - `cargo test -p unicorn-core`: 429 + 17 ok;
  - test nuevo `sources::net_tests::documents_by_url_become_markdown` (servidor en 127.0.0.1): con MIME, con `octet-stream` y extensión, y cortado por `page_bytes`, que da el error;
  - clippy y fmt ok.
- **Sin probar:** contra un sitio real, porque nada de este cambio sale a la red.

Docs: fuentes (documentos por URL: MIME o extensión, aviso, error si llegan cortados), reduccion (los documentos como ejemplo de extractor a Markdown).
