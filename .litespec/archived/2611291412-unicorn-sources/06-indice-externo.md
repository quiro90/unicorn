# 06 · Índice persistente de fuentes externas

Execution: medium

**Prerrequisitos:** 03 (candidatos web), 04 (candidatos MCP) y 05 (documentos leídos).

**Resultado:** lo que ya se trajo de fuentes externas queda indexado y se puede buscar. Repetir una búsqueda o buscar algo parecido aprovecha lo guardado, y si la fuente falla se responde con lo indexado.

## Decisiones
- `~/.unicorn/tmp/sources.db` (el mismo archivo del paso 02) suma tablas de documentos (ref, fuente, título, descripción, contenido extraído y fecha) con FTS5 trigram, como `index/`.
- Con `--web X`/`--mcp Y`, los documentos indexados de esas fuentes entran como una señal RRF más. Si la fuente está `✗`, los indexados igual se entregan y `SOURCES` lo marca: `wikipedia ✗ timeout (3 indexados)`.
- Tope de tamaño (100 MB) con expulsión LRU. `unicorn sources --clear` lo vacía. Nunca se indexa nada del proyecto ahí.

## Tareas
- [ ] Esquema y escritura al recibir candidatos y documentos de `read`.
- [ ] Consulta FTS por fuente e integración en el orquestador del paso 01.
- [ ] La expulsión LRU y `--clear`.

**Hecho (2026-11-29).** Executed: executor; corrections: 0 (una interrupción por el límite de la API, retomada sin cambios parciales).
- Evidencia: fmt, clippy (con y sin `--no-default-features`) y `cargo test --workspace` en verde (core 213). Tests: la fuente se cae y responden los indexados (`fake ✗ timeout (2 indexados)`), el contenido local nunca se indexa, LRU con tope de 300 bytes, `clear` y `read` deja contenido buscable.
- Esquema: `documents` (ref única, source, url, title, description, content, used_at, size) + `documents_fts` (FTS5 trigram, external content, triggers) en `sources.db`, en `sources/store/documents.rs`.
- La escritura central está en `Registry::settle` (candidatos), `WebReader::read` y `Registry::open_mcp` (contenido). Tope: `DOCUMENT_LIMIT` de 100 MB con LRU. `Store::clear_documents()` queda para `--clear` (paso 07).
- Nota: una lectura por URL directa queda indexada con fuente `web`, que no se puede nombrar en `--web`; solo aporta si una búsqueda ya había indexado esa ref.

Docs: fuentes.md — lo traído de fuentes externas se indexa en `sources.db` (FTS5 trigram, LRU de 100 MB) y entra como una señal más en la fusión; si la fuente falla, `SOURCES` muestra `✗ motivo (N indexados)`.

## Aceptación
- Test: se busca con una fuente falsa, se apaga la fuente y se repite la búsqueda; salen los resultados indexados y el estado de la fuente queda marcado.
- Superar el tope expulsa los documentos más viejos.
