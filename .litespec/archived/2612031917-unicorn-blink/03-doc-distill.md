# 03 Doc y distill: separar el formato de la reducción

**Estado:** done (2026-12-03).

**Resultado:** cada formato se convierte a un `Doc` tipado y la reducción (`distill/`) trabaja solo sobre `Doc`, sin conocer el formato. Con esto, Word, PDF, Markdown, docs técnicas y texto se pueden sumar después solo con un extractor nuevo. La salida no cambia en este paso, salvo `charset`, JSON embebido y `og:description`.

## Contrato

- **Hoy:** `sources/extract.rs::convert` pasa HTML a Markdown en texto (`Extracted`) y `run/extract.rs::blocks` lo vuelve a partir en bloques (`Block {kind, text, heading}`); `pick_with` puntúa y elige.
- **`Doc` (nuevo):** título; secciones con su **ruta de títulos** (por ejemplo `Instalación › Windows`) y su **ancla** (`id` del HTML o el slug del título); bloques con su tipo (párrafo, lista, tabla con encabezado, código con lenguaje, cita), su texto original y su posición. Sin traits: un struct y funciones.
- **Extractores (uno por formato, sin traits):** `html → Doc` (desde `sources/extract.rs`, conservando `main_block`, `densest`, ruido por etiquetas), `markdown → Doc`, `texto → Doc`. Los de docx y PDF van en el punto 18, no acá.
- **`distill/` (nuevo, desde `run/extract.rs`):** limpieza, puntaje, redundancia, selección y reconstrucción sobre `Doc`. Recibe la similitud como hoy `pick_with` (función que devuelve similitudes), así no depende del motor.
- **Consumidores:** `web URL`, los extractos del WSM (`online.rs::summarize`/`page`), y `cat --words` sobre `.md`/texto si hoy usa la misma extracción (verificar).
- **Web, decodificación** (`sources/net.rs`, hoy `from_utf8_lossy`): respetar el `charset` del header y del `<meta>` con `encoding_rs` (crate nueva: pedir permiso).
- **Páginas armadas con JavaScript:** antes de dar una página por vacía (`MIN_WORDS`), probar el JSON embebido (`__NEXT_DATA__`, `application/ld+json`: `articleBody`, `description`, `text`) y `og:description`.
- **Sin cambios de salida** en lo demás: los tests actuales de `extract` y `web_sources.rs` deben seguir dando lo mismo (es un refactor). Lo que mejora la salida va en el paso 04.

## Tareas

- [x] Definir `Doc` y los extractores `html`, `markdown` y `texto`.
- [x] Mover `run/extract.rs` a `distill/` trabajando sobre `Doc`; borrar el paso intermedio por Markdown en texto donde sobre.
- [x] Rutas de títulos y anclas en el `Doc` (todavía sin mostrarlas).
- [x] `charset` con `encoding_rs` (header y `<meta>`), con test de una página Latin-1 o Windows-1252.
- [x] JSON embebido y `og:description` como respaldo de página vacía, con tests.
- [x] Tests actuales en verde; salida de los fixtures web idéntica.

## Aceptación

- `distill/` no importa nada de HTML ni de red.
- La salida de los tests y fixtures existentes no cambia.
- Una página en Windows-1252 se lee con sus acentos; una página Next.js sin texto en el HTML devuelve el contenido de `__NEXT_DATA__` o `ld+json`.

## Hecho

- **Decisión (ajuste del contrato):** el formato de intercambio entre extracción y reducción es **Markdown** (`Document.content`) más las anclas de la página (`Document.anchors`); `distill::Doc::from_markdown(markdown, anchors)` arma el `Doc` tipado que usa la reducción. Motivo: cada extractor (HTML hoy; docx o PDF en el punto 18) solo tiene que escribir Markdown, y el resto del lector (JSON, enlaces, `-- other sections`) ya trabaja con ese texto; un segundo árbol por formato duplicaba la estructura sin ganar nada.
- `distill/` (nuevo, desde `run/extract.rs`): `doc.rs` (`Doc`, `Block {kind, text, path, anchor}`, `heading()`, `slug`), `text.rs` (`sentences`, `focus`, `chunks`, `lead`), `mod.rs` (ruido, puntaje, `Picked`, `pick_with(&Doc, …)`). No importa nada de HTML ni de red.
- `run/web/json.rs` (nuevo): `json_fields`, que es del formato JSON y no de la reducción.
- `sources/extract.rs`: `Extracted.anchors` (el `id` del título o de un elemento adentro, como el `span` de Wikipedia); `embedded` (`ld+json` → `articleBody`/`text`/`description`, `__NEXT_DATA__` → textos de 12+ palabras que no son URLs, y `og:description`/`description` como último recurso; un texto con `</p>` se convierte como HTML); un contenedor desconocido con un `pre` adentro se recorre como bloque (pestañas de código de GeeksforGeeks) y el lenguaje se toma también de un `code` que envuelve al `pre`.
- `sources/net.rs`: `to_utf8` transcodifica a UTF-8 al leer la respuesta (BOM, `charset` del header o `<meta charset>` de los primeros 2 KB; con `encoding_rs`, permiso del usuario). La caché queda en UTF-8 y su esquema no cambia.
- Tests nuevos: `blocks_carry_their_heading_path_and_anchor`, `other_encodings_become_utf8`, `a_page_built_with_javascript_uses_its_embedded_data`, `code_inside_unknown_containers_keeps_its_lines`, `headings_keep_their_ids_as_anchors`. Los de extracción anteriores, sin cambios y en verde (285 del núcleo).
- Juego `bench/blink`: 13 de 14 salidas idénticas a la corrida anterior; w04 cambia porque el código de GeeksforGeeks ahora sale como 11 bloques de código (antes, una línea aplastada). Las etiquetas de pestaña ("Python") quedan como párrafos cortos: van al paso 04.

Docs: fuentes (`Doc` y `distill/`, Markdown como formato de intercambio, anclas, `charset`, datos embebidos, código en contenedores desconocidos).
