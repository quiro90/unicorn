# 04 — Skill para agentes (fase 2)

Estado: done · Prerrequisitos: 01, 02, 03
Execution: medium | review: tamaño y precisión de la skill frente a la CLI real
Owner: principal (la redacción de la skill es decisión de diseño; validación con subagentes)

## Resultado

`skills/unicorn/SKILL.md` (nuevo): manual mínimo (≤ 60 líneas) para que un agente use `unicorn` en lugar de explorar directorios o leer archivos completos. Instalable copiándolo a `.claude/skills/unicorn/` (u otro cliente compatible con SKILL.md).

## Contenido requerido

- Cuándo usarlo (localizar código/doc por concepto o nombre) y cuándo no (ya conoces la ruta exacta y el rango).
- `search` y `map` con los flags esenciales y sus valores por defecto reales de la CLI.
- Formular consultas: términos de dominio + identificadores probables; acotar con `--path`/`--include`; `--mode regex` para patrones.
- Leer la salida: `STATUS`, `LIMIT`, `OMITTED`, `low_confidence`; rutas relativas al directorio actual.
- Profundizar: `--detail refs` para barrer barato, `--detail full --include <archivo>` o leer el rango indicado, subir `--max-tokens`, reformular.

## Validación (protocolo)

Tareas sobre este repo (respuesta verificable en el código):
1. ¿Dónde se aplica el presupuesto de tokens y qué ocurre si no caben 3 líneas de un fragmento?
2. ¿Qué archivos se excluyen siempre por sensibles y en qué función?
3. ¿Cómo se elige el símbolo que se muestra para un fragmento de código?
4. ¿Qué fórmula usa la puntuación de un fragmento en modo text?

Cada tarea la resuelven dos subagentes nuevos: A sin Unicorn (Grep/Glob/Read), B solo con la skill y `unicorn` vía shell (Read solo para un rango concreto si hace falta). Se registran tokens del subagente, nº de llamadas a herramientas y corrección de la respuesta. Limitación conocida: el repo es pequeño (≈30 archivos), lo que reduce el ahorro esperable; un repo grande queda para la fase 3 (benchmarks).

## Tareas

- [x] Redactar `skills/unicorn/SKILL.md` y contrastar cada flag con `unicorn search --help`.
- [x] Ejecutar el protocolo (8 subagentes) y registrar resultados aquí.
- [x] Ajustar skill o CLI según hallazgos (cambios de CLI solo si no alteran el contrato acordado; si lo alteran, preguntar).
- [x] Mencionar la skill y su instalación en `README.md`.

## Aceptación

- SKILL.md ≤ 60 líneas, sin flags inexistentes.
- Con la skill, las 4 respuestas son correctas y el agente no recorre directorios manualmente.
- Tabla con/sin Unicorn registrada (tokens, llamadas, corrección), con conclusión honesta aunque el ahorro sea pequeño o negativo.

## Resultados (2026-11-28, subagentes sonnet, repo de ~30 archivos)

| Tarea | A sin Unicorn (tokens / llamadas) | B con skill (tokens / llamadas) | Correcta A / B |
|---|---|---|---|
| 1 presupuesto | 58.3k / 2 | 60.3k / 3 | sí / sí |
| 2 sensibles | 56.3k / 2 | 59.2k / 3 | sí / sí |
| 3 símbolo | 57.6k / 3 | 62.7k / 3 | sí / sí |
| 4 fórmula | 57.7k / 3 | 61.4k / 4 | sí / sí |
| media | 57.5k | 60.9k (+6 %) | 4/4 / 4/4 |

Conclusión: calidad igual (4/4), sin ahorro en un repo pequeño. Los ~50k de contexto base dominan y Grep+Read de archivos cortos ya es barato; la skill añade ~1k. B4 necesitó un `Read` de rango porque las constantes de la cabecera de `score.rs` no salieron en ningún fragmento → candidato a mejora en fase 3 (fragmentos estructurales con tree-sitter). El ahorro debe medirse en un repo grande (benchmarks de fase 3).
Ajustes: ninguno de CLI; skill sin cambios.
Executed: principal; corrections: 0
Docs: skill — `skills/unicorn/SKILL.md` (50 líneas, inglés por eficiencia de tokens); instalación copiando a `.claude/skills/unicorn/`.
