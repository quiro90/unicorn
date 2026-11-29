# 14 — Memoria de búsqueda idéntica y `--offset`

Estado: done · Prerrequisitos: 12 (índice; independiente de 11 y 12b)
Execution: medium | review: que una búsqueda distinta nunca excluya nada de forma implícita

## Resultado

Si el agente repite **exactamente** la misma búsqueda (mismo texto, modo, rutas, filtros y límites), Unicorn devuelve lo siguiente sin repetir lo ya entregado. Cualquier cambio en la búsqueda la ejecuta normal, sin exclusiones automáticas; para saltar resultados se usa `--offset N` explícito.

## Decisiones (usuario, 2026-11-28)

- **Clave:** hash de la consulta normalizada + todos los parámetros que afectan el resultado. Granularidad exacta: "si cambia algo, aplica búsqueda y no excluye automático (debe venir offset explícito)".
- **Qué se recuerda:** cuántos resultados de la lista ordenada ya se entregaron para esa clave (equivale a un offset implícito). El estado vive en una tabla del SQLite del índice (`.unicorn/index.db`); sin índice, en un SQLite equivalente en `.unicorn/`. Expira tras 30 min sin uso y se reinicia con `--fresh`. `UNICORN_SESSION=<id>` separa agentes en paralelo.
- **`--offset N`:** salta los N primeros resultados de la lista ordenada (determinista); combinable con cualquier cambio de parámetros. La cabecera muestra `OFFSET: n` cuando aplica (implícito o explícito).
- Si los archivos cambiaron entre ambas llamadas y el orden ya no es el mismo, se descarta la memoria de esa clave y se busca de cero (comparar el hash de la lista de candidatos).
- `OMITTED` y los refs siguen igual: la memoria no oculta nada en búsquedas nuevas.

## Tareas

- [x] `--offset N` en `search` y en `eval` (args por consulta); cabecera `OFFSET`.
- [x] Memoria por clave en SQLite (`.unicorn/`) con expiración, `--fresh` y `UNICORN_SESSION`.
- [x] Tests de integración: misma búsqueda dos veces → la segunda no repite; búsqueda con un parámetro distinto → resultado completo; `--offset` explícito; archivo modificado → memoria descartada.
- [x] Skill: una línea sobre repetir para "ver más" y `--offset`/`--fresh`.

## Aceptación

- Repetir la misma búsqueda entrega los siguientes resultados; cambiar cualquier parámetro devuelve el resultado completo; `--fresh` reinicia.
- El ahorro de tokens se observa en la parte B de 13 (fragmentos repetidos por tarea).

## Continuación

Executed: executor; corrections: 0. Sin benchmarks (usuario).

Evidencia: `memory.rs` (nuevo, ~100 líneas): clave = xxh3-128 de `UNICORN_SESSION` + opciones de modelos + JSON completo de `Query` (texto con espacios normalizados, modo, rutas, filtros, flags de expansión, límites, detalle y `--offset` explícito; `--format` y `--fresh` fuera de la clave). Tabla `search_memory(key, list, delivered, used_at)` en `<state_dir>/memory.db` (mismo directorio que `semantic.db`; separado de `index.db` para que `unicorn index` no lo toque). Expira a 30 min; `--fresh` reinicia; si cambia el hash de la lista ordenada (ruta+rango) se busca de cero. Agotado → `STATUS: empty` + `HINT: … --fresh`. JSON: campo opcional `offset` (omitido si 0), `schema_version` igual. `eval` nunca usa memoria; aplica `--offset` de sus args. 4 tests de integración nuevos (repetición, parámetro distinto, `--offset`, lista cambiada; incluye `--fresh` y sesiones). Los tests con fixtures aíslan la memoria con `UNICORN_SESSION` y `UNICORN_INDEX_DIR` temporales. Revisión del principal (frontera "nunca excluir implícitamente"): la clave incluye todo `Query`; OK. Matiz: "entregados" se aplica como prefijo de la lista por score; MMR o familias pueden hacer que no coincida exactamente con lo mostrado. fmt, clippy (ambas configs) y 146 + 43 tests OK; smoke en este repo: la segunda búsqueda idéntica mostró `OFFSET: 2` y fragmentos distintos.

Docs: README (opciones) — repetir la misma búsqueda entrega lo siguiente; `--offset N`, `--fresh`, `UNICORN_SESSION`; memoria en `.unicorn/memory.db`, 30 min.
