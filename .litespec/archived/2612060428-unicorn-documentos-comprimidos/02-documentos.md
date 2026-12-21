# 02 · Documentos Office y ODF como Markdown en lectura, búsqueda e índice

## Resultado

`docx`, `xlsx`, `pptx`, `odt`, `ods` y `odp` se leen y se buscan como si fueran `.md`.

- `unicorn cat informe.docx --words "plazo"` devuelve las secciones relevantes del texto convertido, con la línea `-- converted from docx`.
- `unicorn cat datos.xlsx:40-60`, `head` y `sed -n` cortan el texto convertido.
- `unicorn rg "factura"` encuentra la fila de `datos.xlsx`, aunque `rg` real esté instalado.
- El índice guarda el texto convertido (`FileKind::Text`), así el prefiltro y `-- often used with:` funcionan.

## Prerrequisito

Del paso 01: `content::load(&Path) -> Option<Loaded>` y `content::load_bytes(bytes) -> Loaded` como única carga; `FileText` en `content`.

## Decisiones locales

- `content/office/` (nuevo): `to_markdown(kind, bytes) -> Result<Converted { markdown, summary }>`. `kind` sale de la extensión, y el contenido se confirma con la firma de zip `PK\x03\x04`. Usa la crate `zip` para abrir el paquete y `quick-xml` en streaming. Va un archivo por familia: `docx.rs`, `xlsx.rs`, `pptx.rs`, `odf.rs` (los tres ODF comparten lector), y `xml.rs` con lo común.
  - **docx/odt:** los estilos `Heading N`/`Title` pasan a `#`; también listas, tablas en Markdown y párrafos. Imágenes, comentarios y control de cambios no.
  - **xlsx/ods:** `## <hoja>`. Las hojas largas se parten en bloques de N filas, cada uno con `### <hoja> · rows A-B` y la fila de encabezado repetida, para que cada fragmento se entienda solo. Se muestran los valores calculados, no las fórmulas; las fechas salen como el número guardado si el estilo no es de fecha (límite conocido). Una fila es una línea.
  - **pptx/odp:** `## Slide N`, el texto y `> notes:` si hay notas.
  - El resultado pasa el tope de `content` del paso 01: lo que no entra se corta y se avisa en el resumen.
- **`FileText` lleva el formato** (`Format::Markdown` para los convertidos). `chunk::chunk_file_in` y `retrieve.rs:635` deciden por ese dato, no por `is_markdown(path)`. No se agrega un `.md` falso a la ruta.
- **Motor interno cuando hay documentos:**
  - si un objetivo de lectura es un documento, `run/real.rs::run` va al motor interno (la herramienta real imprimiría bytes);
  - en búsquedas de un directorio corre el `rg` real y el motor interno suma `content::opaque_in(scope)` (nuevo: documentos del alcance, desde el índice o el recorrido) con los mismos filtros (`-g`, `-i`, tipos).
  - Se agrega a `Found::Lines` antes del ranking.
- **Salida:** `Output` lleva una nota `-- converted from <kind> (<summary>)` en inglés.

## Tareas

- [x] Agregar `zip` y `quick-xml` a `crates/unicorn-core/Cargo.toml`, previo permiso de descarga, con las features mínimas.
- [x] `content/office/` con los cuatro conversores, y `content::load` los llama por tipo.
- [x] `Format` en `FileText`; `chunk_file_in` y `retrieve::process_file` lo usan.
- [x] `run/real.rs`: motor interno para objetivos de tipo documento; suma de documentos en búsquedas reales (`Family::Search`).
- [x] Nota `-- converted from …` en la salida de lectura.
- [x] Índice: los documentos se guardan como `Text` con el contenido convertido. `SCHEMA_VERSION` sube si cambia una columna.
- [x] Tests con documentos armados en el test con la crate `zip` (sin binarios versionados): título, lista y tabla de un docx; una hoja larga de xlsx con el encabezado repetido; notas de pptx; un odt; un docx roto da una nota, no un pánico.
- [x] Test de integración: `rg` sobre un directorio con un `.rs` y un `.docx` encuentra los dos; `cat x.docx --words` devuelve la sección correcta.
- [x] Docs: `busqueda.md` (qué formatos entran y cómo se fragmentan), `cli.md` (lectura de documentos, la nota de salida), `estado.md` (el índice guarda texto convertido).

## Aceptación y verificación

- Los tests anteriores pasan, con la verificación de Rust de AGENTS.md.
- Manual, con el binario: `unicorn cat` sobre un docx real del usuario devuelve Markdown legible y `--words` elige la sección correcta.

## Resultado de la aplicación (2026-12-06)

- `content/office/`:
  - `mod.rs`: `Kind`, `to_markdown(kind, bytes, max_out)`, `Package` y los tres armados compartidos, `Flow` (texto), `Sheets` (hojas) y `Slides` (diapositivas), sobre `Md`, con tope;
  - `docx.rs`, `xlsx.rs`, `pptx.rs`, `odf.rs`;
  - `xml.rs`, con eventos por nombre local en `&str` (así funciona `quick-xml` 0.42).
- `content::classify(path, bytes, max)` convierte por extensión; un documento dañado es `Binary`. `content::too_large` lee los documentos hasta 20 MB porque están comprimidos; el tope de salida es 1 MB en búsqueda e índice y 20 MB en lecturas. `FileText.converted` lleva el resumen, y `read_text` devuelve `FileText`.
- **Desvíos del plan, más simples:**
  - **Fragmentación:** `chunk::is_markdown` reconoce las extensiones de documentos. Alcanza, porque un documento que no se convierte nunca llega como texto. No hizo falta un campo `Format`.
  - **Nota de salida:** el formato existente `NOTE: ARCHIVO read as Markdown converted from …; line numbers refer to it` (`builtin::converted_note`), en lugar de `-- converted`.
  - **Despacho:** `real::run`:
    - `names_opaque` manda al motor interno las lecturas y búsquedas que nombran un documento;
    - `with_opaque` suma a una búsqueda real de directorio lo que `builtin::search_opaque` encuentra en los documentos del alcance. Reusa el recorrido de `search_in`: no hizo falta un `content::opaque_in` aparte.
  - **Índice:** `SCHEMA_VERSION` 6 → 7. Un índice viejo tiene los documentos como `Binary` con el mismo hash; sin el cambio de versión, quedarían así.
- **Checks:**
  - `cargo test -p unicorn-core`: 422 + 17 ok. Tests nuevos: 6 de `content::office`, `run::tests_tools::documents_are_searched_and_read_like_text` (rg real más el respaldo, `cat`, `FILE:A-B` y `--words`) e `index::write::tests::documents_are_indexed_as_their_markdown`.
  - `cargo clippy -p unicorn-core --all-targets -- -D warnings` ok; `cargo fmt --all --check` ok.
  - **Manual con el binario:** sobre un docx de 8 secciones, `unicorn cat informe.docx --words "cuándo vence la factura"` devuelve solo `# Plazos de pago` con su párrafo, y `unicorn rg -n factura` encuentra la línea del docx.
- **Pendiente para el usuario:** probarlo con un docx o xlsx real suyo.

Docs: cli (sección Documentos: formatos, despacho real/interno, nota y topes), busqueda (carga con `content` y fragmentación de documentos), estado (el índice guarda el Markdown; `SCHEMA_VERSION`).
