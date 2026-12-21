# 12 — Índice SQLite FTS5 incremental (rendimiento)

Estado: done · Prerrequisitos: 09 (adelantado: 09 superó su presupuesto de latencia)
Owner: litespec-medium, intento 2 (Codex). Intento 1 detenido por límite de tokens, confirmado por el usuario. Se conserva el índice parcial; `cargo test --workspace --offline` falla en `corpus.rs` por `Index::load` ausente.
Execution: medium | review: detección de nuevos/modificados/eliminados

## Resultado

Revisión 2026-11-28: el índice se usa para rendimiento. Guarda chunks, campos BM25F, símbolos y aristas del grafo (09), y vectores (11). No cambia la relevancia: debe dar los mismos resultados que la búsqueda directa.


`unicorn index` crea o actualiza `.unicorn/index.db`. `search` usa el índice si existe y busca en directo los archivos obsoletos. `unicorn status` informa del estado del índice.

## Decisiones (ver spec.md)

- `rusqlite` con `bundled`, que incluye FTS5. Tablas:
  - `files(path, size, mtime, hash)`
  - `chunks(id, file_id, start, end, symbol, kind, is_test, content)`
  - FTS5 `chunks_fts(tokens)`, con el texto pre-tokenizado por `tokenize.rs`.
- Indexación incremental: se comparan primero mtime y tamaño; el hash (`xxhash-rust`) solo se calcula si difieren. Los archivos borrados se eliminan del índice.
- Se crea `.unicorn/.gitignore` con `*`.
- `search` con índice:
  - Para detectar obsoletos, el walk solo compara metadatos.
  - Los obsoletos se procesan en directo y la cabecera muestra `STALE: n`.
  - Con más de 50 obsoletos, avisa de que conviene ejecutar `unicorn index`.
- **Revisión 2026-11-28 (principal): el índice es una caché, no otro motor.**
  - El índice guarda el resultado del procesamiento por archivo: chunks, campos BM25F, símbolos, identificadores y aristas.
  - El scoring sigue en Rust y es el mismo código de la búsqueda directa. No se usa `bm25()` de FTS5 para puntuar.
  - FTS5 solo preselecciona los chunks que contienen algún término de la consulta (incluidos los nombres de la segunda pasada de 09). Las estadísticas de corpus (N, df, longitud media por campo) se leen del índice.
  - Resultado exigido: con el índice al día, la misma salida que sin índice. Única diferencia tolerada: la IDF, que pasa a ser global.
  - La segunda pasada (`expand.rs`) y el grafo también leen del índice: sin walk extra.
- `status` muestra archivos, chunks, obsoletos, tamaño de la db, lenguajes y fecha.

## Tareas

- [x] Nuevo `index.rs`: esquema, construcción y actualización.
- [x] Subcomandos `index` y `status`; `search` con índice.
- [x] Tests: crear el índice, modificar 1 archivo (solo se reindexa ese), borrar y añadir archivos.
- [x] `eval` con índice frente a sin índice en puchiapp. Medir tiempo de index, tamaño y latencia.
- [x] `eval` mide la latencia de la búsqueda tal como la ejecuta `search` (con sus límites), aparte del ranking completo que necesita para las métricas. Hoy informa ~2.8 s frente a 1.4 s reales.

## Aceptación

- Tras modificar 1 archivo, `index` reprocesa solo ese y la salida lo informa.
- `search` sobre un índice obsoleto devuelve también lo nuevo (probado con un archivo añadido).
- En puchiapp, las métricas con índice son ≥ a las de sin índice (se tolera −0.02).
- Con el índice al día, `search` en puchiapp tiene p50 ≤ 300 ms.
- Un test compara la salida con índice y sin índice en fixtures: debe ser idéntica.

Executed: executor; corrections: 0
Verificación antes de posponer benchmarks: 2259 archivos, 6298 unidades, 46.9 MB, 1.35 s. En las 10 consultas de puchiapp, salidas compactas idénticas. CLI indexada p50/p95 291/574 ms frente a 643/767 ms directa; Recall@10 0.75, MRR 0.555, nDCG 0.5965. Paridad en fixtures y actualización incremental verificadas.
Docs: índice — Esquema v3: texto completo, tokens por línea y rangos estructurales en SQLite. FTS5 trigram preselecciona archivos para admitir subcadenas. La fragmentación depende de la consulta; el scorer y el grafo calculan IDF y aristas sobre los candidatos de ambas vías para preservar paridad. Esta decisión sustituye la propuesta de IDF global y aristas persistidas. Los vectores corresponden al 11.
