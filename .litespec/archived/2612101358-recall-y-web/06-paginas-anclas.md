# 06 Web: anclas, `<pre>` y tope de página

Estado: done · Requiere: —

## Resultado

- `web URL#ancla` encuentra la sección también cuando el `id` está en el contenedor (`<section id>`).
- Si el ancla no existe, lo dice y lista las secciones, en lugar de devolver el comienzo de la página.
- Una página escrita toda en `<pre>` (RFC viejas, texto plano en HTML) se lee como texto, no como bloques de código omitidos.
- El tope de bytes por página alcanza para documentos grandes como RFC 9110.

## Hallazgos (2026-12-10)

| Comando | Hoy |
|---|---|
| `web https://www.rfc-editor.org/rfc/rfc9110.html#name-retry-after` | la sección 10.2.3 (ok) |
| `web …/rfc9110.html#section-10.2.3` | el Abstract y lo que sigue (5.975 caracteres), sin aviso |
| `web …/rfc9110.html#section-15.5.29` (no existe) | lo mismo, sin aviso |
| `web …/rfc6585.html#section-4` | `(no readable text: the page is built with JavaScript or is empty)` y `-- omitted: 10 code blocks` |
| `web …/rfc9110.html "Retry-After two formats …"` | ok, más `NOTE: page truncated to 1048576 bytes` (la página pesa 1.187.554) |

- `extract.rs::heading_id` (337-342): el `id` del título o de algo que tiene adentro. Nunca el del contenedor.
- `distill::section` (`distill/mod.rs:168`) busca un título con `anchor == ancla`.
- `online.rs:142`: si `section` devuelve `None`, sigue con la página entera, sin nota.
- `extract.rs` convierte `<pre>` en código cercado (`fence`). En una página sin prosa, todo queda como `Kind::Code`; sin pregunta se omite y aparece el mensaje de JavaScript (`online.rs:336`).
- `page_bytes` vale 1 MiB por defecto (`config/mod.rs`, `fuentes.md`).

## Decisiones

- **Alias de ancla:** al recorrer el HTML, el `id` de un `section`, `article` o `div` se anota como alias del primer título que contiene. Va como otra entrada `(texto del título, id)` en `Document.anchors`, después de la del propio título.
  - `Doc::from_markdown` sigue tomando la primera entrada como ancla del bloque.
  - `online.rs` resuelve el fragmento: si ningún bloque lo tiene como ancla, busca el alias en `doc.anchors` y usa la sección de ese título.
  - Sin cambios en `Block` ni en `distill`.
- **Ancla inexistente:** `NOTE: #<ancla> is not on this page` y la lista de secciones (la de `-- other sections:` que ya existe, también sin pregunta).
  - Si la página llegó truncada, se agrega `(the page was cut at N bytes; it may be after the cut)`.
  - Con pregunta, se responde sobre la página entera, como hoy. Sin pregunta, va solo el índice de secciones: no se devuelve el comienzo como si fuera la sección.
- **Páginas de texto en `<pre>`:** si la extracción de una página no produce prosa (ni párrafos ni listas) y sí `<pre>`, esos `<pre>` se emiten como párrafos (cortados por líneas en blanco), no como código. Un `<pre>` dentro de una página con prosa sigue siendo código.
- **Mensaje de página vacía:** `(no readable text: the page is empty or built with JavaScript)` queda solo para cuando de verdad no hubo texto. Con la regla de `<pre>`, el caso de RFC 6585 ya no cae ahí.
- **`page_bytes` de 1 MiB a 4 MiB.**
  - Antes de fijarlo, se mide el tiempo de `web URL "pregunta"` sobre RFC 9110 con los dos topes. Si la diferencia pasa de 1 s, se vuelve a decidir con el usuario.
  - La nota de truncado no cambia.

## Tareas

- [ ] `extract.rs`: alias de contenedor en `anchors`; regla de `<pre>` en páginas sin prosa.
- [ ] `online.rs`: resolver alias, nota de ancla inexistente (con aviso de truncado), índice sin pregunta.
- [ ] `config`: `page_bytes` por defecto en 4 MiB (constante, comentario del catálogo, `config/mod.rs`).
- [ ] Tests:
  - HTML con `<section id="section-1.2"><h3 id="name-x">X</h3>…` → `#section-1.2` y `#name-x` dan la misma sección;
  - un ancla inexistente da la nota y el índice, no el comienzo;
  - una página solo con `<pre>` sin pregunta devuelve texto;
  - una página con prosa y un `<pre>` sigue tratándolo como código.
- [ ] Repetir la tabla de hallazgos contra la red y anotar «después», con los tiempos de `page_bytes`.
- [x] Docs: en `reduccion.md`, anclas (alias de contenedor, ancla inexistente) y páginas en `<pre>`; en `fuentes.md` y `cli.md`, `page_bytes` 4 MB.

## Aceptación

- `cargo test -p unicorn-core sources:: distill:: run::web` en verde.
- Tabla «después»:
  - `#section-10.2.3` da la 10.2.3;
  - `#section-15.5.29` da la nota y el índice;
  - `rfc6585.html#section-4` da texto legible (la sección, o la nota más el índice si el ancla vive dentro del `<pre>`);
  - RFC 9110 deja de truncarse.

## Resultado de checks

- `extract.rs`: el `id` de una `section`, `article` o `div` es otra ancla de su primer título. Un contenedor sin título no le presta su `id` al título que viene después. Una página sin prosa con `pre` (los RFC viejos) lee sus `pre` como párrafos (`markdown_of`, `text_paragraphs`).
- `online.rs`:
  - `summarize` sigue siendo la reducción de un documento.
  - `summarize_page` agrega el ancla. Resuelve el alias (`known_anchor`) y, si la página no la tiene, devuelve el aviso `#x is not on this page` con el índice (`distill::index`), o con pregunta responde sobre la página entera.
  - La búsqueda usa la misma función e ignora el aviso.
- `page_bytes` pasa a 4 MB. RFC 9110 (1.187.554 bytes) con la misma pregunta:

| Tope | 1ª corrida | 2ª y 3ª (caché) | Truncada |
|---|---|---|---|
| 1 MB | 4.337 ms | 552 / 595 ms | sí |
| 4 MB | 1.210 ms | 542 / 559 ms | no |

- En vivo:
  - `rfc9110.html#section-10.2.3` → la 10.2.3 Retry-After entera.
  - `#section-15.5.29` → `NOTE: #section-15.5.29 is not on this page` con el índice.
  - `rfc6585.html` y `.txt` → texto legible; con pregunta, la sección 4 (429).
- Tests:
  - `a_section_id_is_another_anchor_of_its_first_heading`;
  - `a_page_of_preformatted_text_reads_as_paragraphs`;
  - `the_id_of_a_section_container_reads_that_section`;
  - `a_missing_anchor_says_so_and_lists_the_sections`.

Docs: reduccion, fuentes, cli. Alias de ancla por contenedor, aviso de ancla inexistente, páginas en `<pre>` como texto y `page_bytes` 4 MB.
