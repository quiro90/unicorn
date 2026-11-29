# 06 — `unicorn eval` y benchmark base en puchiapp

Estado: done · Prerrequisitos: 05
Execution: medium | review: cálculo de métricas (Recall@k, MRR, nDCG)

## Resultado

Métricas objetivas de recuperación y un baseline de la CLI actual (v2), sobre los fixtures y sobre un repo real grande: puchiapp (repo privado) (~530 C#, ~300 Dart, ~875 md; decisión del usuario). Los pasos siguientes se comparan contra este baseline.

## `unicorn eval` (nuevo `crates/unicorn-core/src/eval.rs`, subcomando en `main.rs`)

`unicorn eval <queries.json> [--k 10] [--format compact|json]`. Cada consulta se ejecuta con `retrieve` + `build_context`, igual que `search`.

```json
{ "root": "C:/ruta/al/repo", "queries": [
  { "id": "q1", "query": "token budget", "args": ["--include", "*.rs"],
    "relevant": [ { "path": "src/context.rs", "lines": [14, 41] }, { "path": "src/model.rs" } ] } ] }
```
- `root` se usa como `--path`; las rutas de `relevant` son relativas a él. `args` admite los flags de `search`.
- Acierto: un fragmento del mismo archivo cuyo rango se solapa con `lines`, o cualquier fragmento del archivo si no hay `lines`.
- Recall, MRR y nDCG se calculan sobre la lista clasificada completa, antes de los límites. Los tokens se miden sobre la salida entregada.
- Métricas por consulta y medias: Recall@k, Precision@k, MRR, nDCG@k (ganancia binaria), tokens entregados y latencia en ms. Del total también la latencia p50/p95.

## Datos

- `bench/fixtures-basic.json` (nuevo): 6–8 consultas sobre `tests/fixtures/basic`. Se versiona y lo usa un test de integración.
- `bench/puchiapp.local.json` (nuevo): 10 consultas con relevancia verificada leyendo el código. Va en `.gitignore` con la regla `bench/*.local.json`, porque describe código privado del usuario.
  - Reparto: 4 por nombre (identificadores), 4 por concepto (sin el nombre exacto) y 2 sobre documentación.
  - Mezclar consultas en C# y en Dart.

## Tareas

- [x] `eval.rs` con tests unitarios de las métricas (casos calculados a mano).
- [x] Subcomando `eval` con salida compact (tabla corta) y json.
- [x] `bench/fixtures-basic.json` + test de integración (Recall@10 = 1.0 en esos fixtures).
- [x] `bench/puchiapp.local.json` con 10 consultas verificadas.
- [x] Registrar el baseline (métricas + tiempo total) en este paso.
- [x] Comparación con agentes en puchiapp: 4 tareas (2 por nombre, 2 por concepto), A (Grep/Glob/Read) frente a B (skill + unicorn). Registrar tokens, llamadas y corrección.

## Aceptación

- Las métricas coinciden con los casos calculados a mano.
- `unicorn eval bench/fixtures-basic.json` → Recall@10 = 1.0.
- Baseline de puchiapp y tabla de agentes registrados, con conclusión honesta.

## Evidencia (eval, fixtures)

- `eval.rs` (core) + subcomando `unicorn eval <queries.json> [--k 10] [--format compact|json]`; `args` por consulta se parsean con el parser de `search`; `root` relativo se resuelve contra el directorio del archivo de consultas. Rutas comparadas con normalización absoluta/`/` (minúsculas en Windows).
- Definiciones fijadas: Precision@k = fragmentos con acierto en top-k / min(k, resultados); nDCG con ganancia 1 solo para el primer fragmento que cubre una entrada nueva; MRR sobre toda la lista; métricas sobre `retrieved.ranked` completo (antes de min_score y límites); tokens = `response.tokens.used`; latencia = retrieve + build_context.
- Tests unitarios de métricas calculados a mano (k=3, k=4, MRR más allá de k, perfecto/vacío, duplicados, percentil, solape de líneas). `cargo test --workspace` OK (core 40, cli 19) y `cargo clippy --workspace --all-targets -- -D warnings` limpio.
- `unicorn eval bench/fixtures-basic.json` (8 consultas): Recall@10 = 1.00, MRR = 1.00, nDCG@10 = 1.00, P@10 = 0.44, ~108 tokens medios, p50 9.2 ms. Test de integración `eval_fixtures_basic_has_full_recall`.
- Pendiente (otro worker/principal): `bench/puchiapp.local.json`, baseline y comparación con agentes.

## Baseline puchiapp (2026-11-28, release, sin índice)

| Conjunto | R@10 | MRR | nDCG@10 | tokens | p50 |
|---|---|---|---|---|---|
| por nombre (n1-n4) | 1.00 | 1.00 | 1.00 | ~1415 | ~590 ms |
| por concepto (c1-c4) | 1.00 | 0.47 | 0.56 | ~1455 | ~790 ms |
| docs (d1-d2), ocultos excluidos | 0.00 | 0.00 | 0.00 | — | — |
| **total v2** | 0.80 | 0.59 | 0.62 | 1448 | 600 ms |
| total con ocultos incluidos | 0.75 | 0.57 | 0.58 | 1437 | 620 ms |

- Hallazgo: los docs viven en `.litespec/docs/` (oculto). Decisión del usuario (2026-11-28): **incluir ocultos por defecto**, `--no-hidden` para omitirlos (`Query.hidden`, `walk.rs`). Con eso los docs aparecen, pero en los puestos 11-14: las consultas están en inglés y los docs en español. Es un caso para embeddings (paso 10). Las carpetas ocultas `.claude/` y `.agents/` añaden ruido (c4 bajó de MRR 1.0 a 0.5).
- Todas las respuestas usan casi todo el presupuesto (~1450 de 1500 tokens).

## Agentes en puchiapp (sonnet)

| Tarea | A Grep/Read (tokens / llamadas) | B skill + unicorn | Correcta A / B |
|---|---|---|---|
| 1 CalculateDelay (nombre) | 55.6k / 2 | 58.1k / 2 | sí / sí |
| 2 GeoCache miss (nombre) | 55.9k / 2 | 58.8k / 2 | sí / sí |
| 3 renovación de sesión (concepto) | 59.4k / 4 | 60.4k / 3 | sí / sí |
| 4 push 404/410 (concepto) | 59.6k / 3 | 60.3k / 3 | sí / sí (B no abrió `IsDeadSubscription`) |
| media | 57.6k | 59.4k (+3 %) | 4/4 / 4/4 |

Conclusión: también en un repo de ~830 archivos de código, Grep+Read gana por ~1.8k marginales. En las tareas por concepto la diferencia se reduce y B hace menos llamadas. B entrega ~1.5k tokens por búsqueda frente a pocas líneas de Grep. Además, B cita líneas *aproximadas*, porque el contenido de los fragmentos no lleva números de línea. Las palancas para los pasos siguientes son fragmentos exactos (07, tree-sitter), más precisión por concepto (10) y que el texto entregado permita citar líneas exactas.
Executed: executor (eval) + principal (consultas, agentes, ocultos); corrections: 0
Docs: eval — `unicorn eval <queries.json>`; recall/MRR/nDCG sobre la lista completa; consultas privadas en `bench/*.local.json`; ocultos incluidos por defecto.
