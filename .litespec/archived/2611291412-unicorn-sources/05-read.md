# 05 · `unicorn read`

Execution: medium

**Prerrequisitos:** 01 (ref canónica y `Source::read`), 02 (HTTP y caché) y 04 (`McpSource` para refs `mcp:`).

**Resultado:** `unicorn read <ref> [--query "..."]` devuelve solo las secciones relevantes del contenido, dentro del presupuesto y con referencias citables.

## Decisiones
- Refs: `web:<url>` o una URL `http(s)` directa, `mcp:<server>:<id>` (herramienta de lectura del mapeo) y la ruta de un archivo local (lo lee de disco con las mismas exclusiones fijas).
- Extracción HTML: se quitan `script`, `style`, `nav`, `header`, `footer`, `aside`, formularios e imágenes. Se busca el bloque principal (`main`/`article` o el de más texto) y se conservan título, encabezados, párrafos, listas, tablas simples y `pre/code`. El resultado es Markdown liviano. Se usa un parser HTML ligero; si pesa, va detrás de `web`.
- Fragmentación con el chunker Markdown de `chunk.rs` (por encabezados). Con `--query`, ranking BM25F + presupuesto con `build_context`; sin `--query`, las primeras secciones dentro del presupuesto y el resto como refs (`#sección`).
- Una página casi vacía después de extraer (SPA) responde con el estado `empty` y el aviso `la página requiere JavaScript`. No hay navegador headless.
- La salida va encabezada con la fuente y la URL, y se trata como dato citado.

## Tareas
- [ ] Extractor HTML → Markdown con tests de fixtures (artículo con nav, scripts y SPA vacía).
- [ ] El subcomando `read` y su ruteo por tipo de ref, con presupuesto y `--query`.
- [ ] La rama de lectura de `McpSource` y la de archivos locales.

**Hecho (2026-11-29).** Executed: executor; corrections: 1 (aviso de truncado y extracción de `.html` local).
- Evidencia: fmt, clippy (con y sin `--no-default-features`) y `cargo test --workspace` en verde (CLI `tests/read.rs` 9: página grande con 1500 tokens como máximo, `--query` pone OAuth primero, SPA `empty` con aviso, `.env`/`server.key` excluidos, truncado, `.html` local; `mcp_source.rs` con `read mcp:fake:PROJ-1`).
- Módulos: `sources/extract.rs` (`convert`, detrás de `web`), `sources/read.rs` (`Target`, `Opened{warnings}`, `open_file`, `Read`) y `sources/web/reader.rs` (`WebReader`, fuente genérica "web" con Policy, robots y caché).
- Reutiliza `chunk_file` (Markdown por encabezados; ahora parte las secciones largas en tramos de 120 líneas), `rank::rank` y `build_context`/`render_*`.
- La salida es la de `search` con la cabecera `SOURCE`/`URL|PATH|ID`/`TITLE`/`DATA`. En JSON suma `document`.
- Ajustes: las secciones externas se identifican por el símbolo de la sección (`Doc > H2 > H3`), no con `#fragmento` en la ref; la detección de HTML se hace por el inicio del cuerpo; en `context.rs`, el descarte por contención solo aplica a orígenes con líneas.

Docs: cli.md — `unicorn read <web:url|url|mcp:server:id|archivo> [--query]` limpia el HTML (main/article o el bloque más denso), parte por encabezados y devuelve las secciones relevantes dentro del presupuesto; avisa si la página requiere JS o llegó truncada.

## Aceptación
- Un fixture de 150 KB con scripts y nav: la salida no tiene `<script>` ni texto de menú y no pasa de 1500 tokens.
- `read <fixture> --query "oauth token"` entrega primero la sección que contiene esos términos.
- `read .env` da error por la exclusión fija.
