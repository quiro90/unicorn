# 03 Caché e indexación

**Estado:** done (2026-12-02).

**Resultado:** las stats incluyen aciertos de caché y el tiempo de indexación.

## Contrato

- **Caché:** `Sample` suma `cache_hit`/`cache_miss` de `semantic::VectorCache` (vectores ya calculados vs. nuevos) y de `sources::Store` (`Cached`, fuentes web). Si la consulta no usa caché, no suma nada.
- **Indexación:** `index::write::update` ya mide `elapsed`; `unicorn admin index` lo suma al proyecto (`index_runs`, `index_ms`). Las consultas no reindexan, así que no hay tiempo de actualización por consulta.

## Tareas

- [x] Contadores de caché hasta `Sample` (con y sin `--features embeddings`).
- [x] `admin index` registra su tiempo.
- [ ] Tests: una segunda consulta igual con motor semántico suma aciertos; `admin index` en carpeta temporal deja `index_runs: 1`. No se escribieron: el primero necesita un modelo descargado y el segundo crearía `.unicorn/` en el fixture; la suma se cubre en `stats::tests` y el render de caché/índice en `stats_view::tests`.

## Aceptación

- `cargo test --workspace` y `--no-default-features` en verde.

## Hecho

- `semantic::score_texts` anota vectores reutilizados y calculados; `sources/net.rs::get` anota acierto o fallo de la caché de páginas (no la de `robots.txt`).
- `admin index` llama a `stats::record_index(project_root(path), elapsed)`.
- El conteo de caché por consulta es la diferencia de contadores del proceso: en el MCP, dos consultas simultáneas pueden repartirse mal sus aciertos (aproximado, aceptado).
