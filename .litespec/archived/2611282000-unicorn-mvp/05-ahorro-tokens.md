# 05 — Ahorro de tokens: defaults, detalle auto, tests abajo, skill corta

Estado: done · Prerrequisitos: 04
Execution: medium | review: que el filtro por score nunca oculte resultados sin avisar
Owner: principal

## Motivo

La validación de 04 dio un 45 % más de tokens marginales con Unicorn (≈11k frente a ≈7,5k sobre la base de ~50k). Causas: presupuesto por defecto alto, tests en los primeros puestos, contenido completo para todos los fragmentos, metadatos redundantes y una skill larga.
Acuerdo del usuario (2026-11-28): por defecto descartar las coincidencias bajas (solo media y alta), reducir los fragmentos por defecto y acortar la skill. Las demás mejoras propuestas se aplican también.

## Cambios de contrato (continuidad: `replace` de defaults y formato compact; JSON compatible, con campos añadidos)

- Defaults: `--max-tokens 1500`, `--max-fragments 8`, `--max-files 6`, `--min-score 0.33` (equivale a relevancia media), `--detail auto`.
- `--detail auto` (nuevo, por defecto): los 3 primeros fragmentos llevan contenido y el resto solo cabecera. `fragments`, `refs` y `full` no cambian.
- Filtro por score sin pérdida silenciosa: se cuentan los descartados (`below_min`). La cabecera muestra `LOW: n` si n > 0. Si no queda ningún fragmento por encima del umbral, el estado es `low_confidence` y se entregan como refs los 3 mejores descartados. `--min-score 0` desactiva el filtro.
- Salida compacta más corta: `[n] ruta:a-b Símbolo (tipo) 0.92 [t1,t2]` en una sola línea; desaparecen el texto de relevancia y la línea `match:`. Los `WARN` de archivos omitidos (binarios o grandes) solo se muestran en JSON.
- Penalización de tests: score × 0.6 si la ruta contiene `test`/`tests`/`spec` como segmento o sufijo (`_test.`, `.test.`, `_spec.`), o si el fragmento está en un bloque `#[cfg(test)]`/`mod tests`. No se aplica si la consulta contiene `test`.
- Skill: unas 25 líneas, sin explicaciones redundantes.

## Tareas

- [x] Defaults y `Detail::Auto` en `model.rs` y `main.rs`.
- [x] `below_min`, estado y refs de respaldo en `context.rs`.
- [x] Formato de una línea en `render.rs`; WARN solo en JSON.
- [x] Penalización de tests en `retrieve.rs`/`score.rs`.
- [x] Tests actualizados y nuevos para el filtro, `auto` y la penalización.
- [x] Reducir la skill; actualizar README.
- [x] Repetir la comparación de 04 (mismas 4 tareas, A frente a B) y registrar los tokens marginales.

## Aceptación

- `cargo test` y clippy pasan.
- `search "build_context budget" --path crates`: el top-3 no contiene funciones de test.
- Una consulta donde todo queda por debajo del umbral muestra `STATUS: low_confidence` y refs, nunca un `empty` silencioso.
- Comparación registrada con conclusión honesta.

## Resultados (2026-11-28)

Checks: `cargo test --workspace` → 32 core + 18 integración passed; clippy `-D warnings` limpio. `search "build_context budget" --path crates` → top-3 sin tests, ~665 tokens (antes hasta ~4000). Consulta con todo bajo el umbral → `low_confidence` + refs. Skill: 18 líneas / ~250 tokens (antes 50 / ~750).

| Tarea | A sin Unicorn | B v1 (04) | B v2 (05) |
|---|---|---|---|
| 1 presupuesto | 58.3k / 2 | 60.3k / 3 | 60.6k / 4 |
| 2 sensibles | 56.3k / 2 | 59.2k / 3 | 58.4k / 3 |
| 3 símbolo | 57.6k / 3 | 62.7k / 3 | 60.6k / 4 |
| 4 fórmula | 57.7k / 3 | 61.4k / 4 | 57.6k / 3 |
| media | 57.5k | 60.9k | 59.3k |
| marginal (base ~50k, estimación) | ~7.5k | ~10.9k | ~9.3k |

Conclusión: v2 reduce un ~15 % el coste marginal frente a v1, pero sigue ~25 % por encima de Grep+Read en este repo pequeño. Calidad: 4/4 correctas; B3 y B4 algo menos completas (corte por `max-fragment-lines` en `find_symbol`; B4 no exploró `coverage`). A se midió antes de estos cambios de código (diferencias de tamaño menores). El ahorro real queda por demostrar en un repo grande (fase 3).
Executed: principal; corrections: 0
Docs: cli-contract — defaults 1500 tokens / 8 fragmentos / 6 archivos / min-score 0.33 / detail auto (3 con contenido); `LOW: n` en cabecera; `below_min` en JSON; WARN solo en JSON; tests ×0.6.
