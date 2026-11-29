# 13 — Medición final reducida y cierre de la fase 3

Estado: done (alcance reducido por el usuario; parte B por motor hecha; `eval` semántico excluido) · Prerrequisitos: 10, 11, 12b, 14
Owner: principal (ejecución directa; autorizado por el usuario: "Aprobado, ejecútalo")
Execution: medium | review: que la medición no crezca más allá del presupuesto fijado

## Motivo

Revisión del usuario (2026-11-28): agrupar todas las mediciones pendientes (eval del 10, calibración del reranker y eval del 11, benchmarks del 13) en un solo paso. El código de 10 está cerrado; 11 se rediseñó (perezoso) y se sumaron 12b y 14. Se ajusta código solo si la medición muestra una mejora clara; si no, se deja como está. Presupuesto bajo de tokens: "explorar un repo está bien, pero no 12 veces o de 12 formas distintas".

## Diseño (presupuesto fijo)

**Parte A — `eval` en CLI, sin agentes (barata).** Sobre puchiapp (`bench/puchiapp.local.json`, índice al día). Máximo 5 corridas:
1. Línea base: léxico actual, sin expansión.
2. Expansión completa: `--stem --synonyms --prf`.
3. Solo si (2) cambia las métricas en más de ±0.02: una corrida por técnica separada, como máximo 3 corridas. Si no cambia, las técnicas quedan opt-in sin más medición.
4. `--mode hybrid` con `semantic = "potion"` (12b).
5. `--mode hybrid` con `semantic = "qwen"` perezoso (11).
6. Lo mismo que 5 con `--rerank`.
- Se registran: R@10, MRR, nDCG@10, tokens y p50 de `eval` (en frío y en caliente para 4–6). También el tiempo de `index` y el tamaño de `.unicorn/` (salida de `status`). La RAM pico no se mide.
- Objetivo de 4–6: dejar documentado el intercambio velocidad/calidad para que el instalador lo explique al elegir motor.
- Las salidas se resumen en una tabla; no se pegan completas.

**Parte B — agentes (cara, reducida).** Solo las tareas de flujo de 07c (T5, T6, T7), donde B salió parcial. Una corrida de la variante B (skill + `unicorn` con los defaults resultantes y el motor semántico que mejor rinda en A). En total, 3 agentes sonnet. Se cuenta además cuántos fragmentos repetidos recibe cada agente (efecto de 14).
- Las variantes A (Grep/Read) y C (Explore) **no se repiten**: no dependen de Unicorn, así que se reutilizan los datos de 07c como referencia.
- Las tareas por nombre y concepto no se repiten: `eval` cubre su regresión.

## Decisiones derivadas

- **Defaults:** una técnica de expansión se activa por defecto solo si mejora nDCG@10 o R@10 en ≥ 0.02 sin empeorar n1–n4. El motor semántico lo elige el instalador (`config.toml`), no un default del programa; la medición solo documenta su efecto. El reranker queda opt-in salvo que mejore y cumpla el tope de 15 s.
- **Peso del reranker:** se mantiene 0.5. Se prueba otro valor solo si (6) empeora a (5).
- Cualquier ajuste de código derivado se hace aquí, con `cargo test --workspace` y clippy como verificación.

## Tareas

- [x] Parte A léxica: corridas 1–3 y tabla de resultados.
- [x] Aplicar los defaults léxicos según el criterio (sinónimos por defecto).
- Excluida del alcance (usuario, 2026-11-28): Parte A semántica, corridas 4–6 de `eval`; queda para una medición aparte.
- [x] Parte B (rehecha por pedido del usuario, ver abajo). Original: 3 agentes B en T5–T7, calificados contra `bench/puchiapp-tasks.local.md`, comparados con A y C de 07c.
- [x] Skill final (≤ 25 líneas) y README con los defaults resultantes. `unicorn status` informa el motor activo (`SEMANTIC: qwen|potion|none`) y la skill indica a la IA que lo consulte una vez y use `--mode semantic`/`hybrid` solo si hay motor; el instalador (y el MCP futuro) dejan predefinido el motor en `config.toml`.
- [x] Verificación global de la aceptación de spec.md, con conclusión breve y honesta.

## Aceptación

- Tabla de A con las corridas 1–6; los defaults coinciden con el criterio.
- Flujo (T5–T7): B sin parciales y con costo ≤ 60 % del A de 07c. Si no se cumple, se registra y se cierra igual (sin iterar más mediciones).
- Pendiente aceptado: Linux/macOS sin verificar (opcional, usuario).

## Presupuesto

Máximo 8 corridas de `eval` (5 ya hechas) y 3 agentes. Si algo sugiere medir más, se le pregunta al usuario antes de hacerlo.

## Progreso (principal, 2026-11-28)

Parte A, puchiapp con índice (`UNICORN_INDEX_DIR=target/bench-index/puchiapp`, reconstruido: 2259 archivos, 6298 chunks, 48.3 MB, 1.9 s):

| Corrida | R@10 | MRR | nDCG@10 | tokens | p50 ms |
|---|---|---|---|---|---|
| 1 base (sin expansión) | 0.75 | 0.55 | 0.60 | 480 | 306 |
| 2 stem+synonyms+prf | 0.60 | 0.57 | 0.57 | 836 | 992 |
| 3a stem | 0.70 | 0.57 | 0.59 | 794 | 476 |
| 3b synonyms | **0.80** | 0.56 | **0.61** | 501 | 362 |
| 3c prf | 0.75 | 0.57 | 0.61 | 490 | 533 |

n1–n4 = 1.00 en todas. Decisión por criterio: **sinónimos activos por defecto** (R@10 +0.05); stemming y PRF quedan opt-in (stem empeora R@10 y sube tokens; PRF no mejora R@10 y suma +74 % de latencia). Implementado: `--no-synonyms` (y `--synonyms` oculto por compatibilidad) en `main.rs`; test de integración ajustado; 135 + 39 tests y clippy OK.

Corridas 4–5 (embeddings): `index --embed` cancelado por el usuario tras 19 min (~20 % estimado, ~90 min en total; 7 núcleos, 940 MB). Causa: se vectorizan todos los archivos de texto (~2.9 M tokens), incluidos datos sin valor semántico (`json` 33 % del texto, sobre todo stickers Lottie de `frontend/assets`, y `svg`), un contexto llama.cpp nuevo por chunk y hasta 2048 tokens por chunk. El índice se recuperó con `unicorn index` (transacción revertida). Decisión del usuario: rediseño perezoso de 11, motor potion en 12b y memoria de búsqueda en 14; las corridas semánticas se renumeran 4–6.

## Cierre (principal, 2026-11-28)

Decisión del usuario: "desarrolla todo… no hagas pruebas exhaustivas o benchmark… que el código esté OK, limpio y que funcione (compilación/test); las mediciones las hacemos aparte". Las corridas `eval` 4–6 y la parte B salen del alcance de este cierre (quedan para una medición aparte; presupuesto restante: 3 corridas de `eval` y 3 agentes).

- Skill `skills/unicorn/SKILL.md` (24 líneas): sinónimos por defecto (`--no-synonyms`), `unicorn status` → `SEMANTIC: qwen|potion|none` decide si usar `semantic`/`hybrid`, `SEMANTIC: timeout`, repetir para ver más, `--offset`, `--fresh`, `UNICORN_SESSION`. README: sinónimos por defecto, dos motores (potion rápido / qwen calidad), `--embed-model` acepta `.gguf` o carpeta potion. Sin menciones de `index --embed`.
- Arreglo: `unicorn status` sin índice ya no falla; imprime `INDEX: none …` y `SEMANTIC:` (la skill pide consultarlo). Test `status_without_index_still_reports_the_semantic_engine`.
- Verificación: `cargo fmt --all --check` OK; `cargo clippy --workspace --all-targets` limpio por defecto y con `--features embeddings`; `cargo test --workspace` 146 core + 44 integración OK. Binario sin feature: `--mode semantic` responde con el comando para habilitarlo.

Executed: principal; corrections: 0.
Docs: README/skill — sinónimos por defecto; motor semántico elegido por el instalador y consultado con `unicorn status`; repetir la misma búsqueda = siguiente página (`--offset`, `--fresh`).

## Parte B — agentes por motor (usuario, 2026-11-28)

Pedido del usuario: "una vuelta con potion, otra con común, última Qwen… si tarda más de 2 minutos la para; en el instalador aclaramos que Qwen puede dar mejores resultados pero requiere un PC más potente". Foco: Unicorn frente a la búsqueda nativa de Claude (A Grep/Read y C Explore de 07c, reutilizados). 9 agentes sonnet, T5–T7, 1 corrida, skill final inline; cada variante es una instalación `target/bench-agents/<motor>/bin` con su `config.toml` y un envoltorio por tarea (`UNICORN_SESSION` propio, `timeout 120`). Rondas potion y léxico en paralelo; Qwen secuencial (CPU) con caché semántica fría. Detalle en `target/bench-agents/results.md` (local).

| Variante | T5 login | T6 ubicación | T7 push | Contexto final (k) | Llamadas | Pared por tarea | Costo T5–T7 | vs A |
|---|---|---|---|---|---|---|---|---|
| A Grep/Read (07c) | ✓ | ✓ | ✓ | 89 / 74 / 75 | 10 / 11 / 10 | — | 2263k | 100 % |
| C Explore (07c) | ✓ | ✓ | ✓ (leyó `.env`) | 58 / 57 / 53 | 5 / 9 / 3 | — | 1273k | 56 % |
| B Unicorn 07c | ✓ | parcial | parcial | 65 / 62 / 64 | 4 / 4 / 7 | — | 1058k | 47 % |
| Unicorn léxico | ✓ | ✓ | ✓ | 70 / 70 / 65 | 7 / 6 / 5 | 19–26 s | 1285k | 57 % |
| Unicorn potion | parcial (sin lado Flutter) | ✓ | ✓ | 68 / 68 / 64 | 6 / 5 / 4 | 20–27 s | 1087k | 48 % |
| Unicorn Qwen | ✓ (la más completa: 9 fallos → bloqueo 15 min) | ✓ | ✓ | 68 / 65 / 66 | 8 / 4 / 6 | 33–55 s | 1265k | 56 % |

Costo = Σ contexto por turno ≈ (llamadas+1)·(54k+final)/2, misma fórmula que 07c (C: base 38k + 110k del principal). Llamadas = herramientas del subagente. Qwen: 7 búsquedas `hybrid` de 11.9–14.8 s, ninguna con `SEMANTIC: timeout` ni corte de 2 min; búsquedas por símbolo/mixed 0.13–0.19 s. Fragmentos repetidos por agente (efecto de 14): 0–1 salvo potion T5 (3) y léxico T6 (4).

Conclusión (1 corrida, ±10 % es ruido):
- Criterio "sin parciales y costo ≤ 60 % de A": **cumplido por léxico (57 %) y Qwen (56 %)**; potion es la más barata (48 %) pero dejó T5 parcial. Los parciales de 07c (T6, T7) desaparecen en las tres variantes (efecto de 08–10).
- Frente a Explore (C): mismo costo con léxico/Qwen y −15 % con potion, sin leer archivos sensibles y dejando el contexto principal en ~+10–15k frente a ~+2k del informe de C.
- Qwen da la respuesta más completa pero tarda 2× en pared; potion no mostró ventaja de calidad sobre el léxico en estas tareas.
- Instalador (decisión del usuario): ofrecer potion como opción rápida y Qwen como "mejores resultados, requiere un PC más potente".
