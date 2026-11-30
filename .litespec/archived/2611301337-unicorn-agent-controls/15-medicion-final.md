# 15 Medición final del cambio

**Estado:** done (2026-11-30). B empata con la primera ronda; el usuario lo acepta ("que no demuestre cambios en costo no es malo, faltan pruebas: archivos, web, agentes sin indexación") y la medición comparativa sigue en `unicorn-final-eval`.

**Resultado:** se sabe si los pasos 09–14 mejoran lo que la IA hace con Unicorn, con las mismas pruebas fijas del paso 00. No es la medición comparativa contra herramientas nativas (`unicorn-final-eval`, cambio propio).

- A (sin agentes): A-base, A-rutas, A-controles y A-archivos con el binario final frente a `s07` (fin de la primera ronda). Casos nuevos: las formas de `--include` del paso 09, `files` (A-archivos) y `read` con `:línea`, `:a-b` y `#nombre` sobre las decisivas de q01–q10.
- B (Sonnet, 1 corrida por pregunta, 9 dev): skill final frente a `results/B-final.tsv`. Se mira: correctas, llamadas, tokens y uso de los flags y comandos nuevos (`--include`, `--regex`, `files`, `read`).
- Al final, una sola corrida de las reservadas (q06, q08, q12, q13).
- Privado: todo en `Desarrollo/unicorn-bench-dev/` (`results/`, `notas.md`). No va a `BENCHMARKS.md`, `bench/results/`, los README ni `.litespec/docs/benchmarks.md`.

## Tareas

- [x] Casos nuevos en `scripts/run_all.py` (A-include: formas de `--include` con carpeta para q05/q07, corridas también con `s07`; A-read: `ruta:línea` y `ruta:a-b` por decisiva de dev).
- [x] Correr A; registrar en `notas.md`.
- [x] Correr B (OK del usuario, 2026-11-30). Las reservadas ya corrieron en A-base.
- [x] Si algo empeora, hablarlo con el usuario antes de cerrar: hablado; se acepta el empate (2026-11-30).

## Aceptación

- A-base sin cambios sin flags.
- B: 9/9 correctas o más, sin más llamadas ni tokens que `B-final`.
- Checks globales en verde.

## Resultados A (binario r2, privados en `unicorn-bench-dev/results/`)

- A-base: igual que `final` (1 fila reservada con una línea más de contenido, mismas decisivas).
- A-controles (`--kind`, `--must`, `--not`, `--prefer`, `--near`): 68/68 iguales a `s07`. A-rutas: iguales.
- A-include: con `s07`, todas `empty`; con r2, todas con la decisiva visible, y q07 gana la segunda decisiva.
- A-archivos: `unicorn files` encuentra los dos ejecutables (187 y 459 ms).
- A-read: ver el paso 12.

## Resultados B (Sonnet, 1 corrida, 9 dev; `results/B-r2.tsv` frente a `B-final.tsv`)

| | final | r2 |
|---|---|---|
| correctas | 9/9 | 9/9 |
| llamadas a unicorn | 27 | 29 |
| Read del agente | 3 | 4 |
| usos de herramienta | 38 | 41 |
| tokens | 561 022 | 564 061 (+0,5 %) |
| tiempo | 400 s | 283 s (no comparable: latencia del servicio) |

- Por pregunta:
  - menos llamadas en q01 (2 → 1), q02 (4 → 2), q04 (5 → 4) y q09 (4 → 3);
  - más en q05 (2 → 4) y sobre todo q11 (3 → 7: la respuesta es "no hay evidencia" y el agente probó siete regex antes de concluir).
- Uso de lo nuevo:
  - `--regex` en 9 llamadas (reemplaza a `--mode regex`), `--kind` en 2, `read ruta:a-b` en 1 (q03);
  - ninguna pregunta pedía `files` ni `--include` con carpeta.
- Dos agentes usaron el Read propio (q02: líneas 1-200, contra la regla del protocolo; q04: 3 rangos) en lugar de `unicorn read ruta:línea`.
- Lectura honesta:
  - con 1 corrida, B no muestra diferencia de costo; los ~58k tokens fijos por agente (prompt del sistema) tapan las diferencias de salida;
  - la mejora medible de esta ronda está en A (`--include` con carpeta, `read` acotado, `files`);
  - el próximo paso es que el agente elija `read ruta:línea` en vez de su Read (guía o sugerencias en la salida, spec aparte).

## Decisión (usuario, 2026-11-30)

Se cierra aceptando el empate en B. La comparación con más agentes (Claude Code, Codex, opencode con GLM, MiniMax Code), más corridas y escenarios de archivos y web va en `unicorn-final-eval`.

Docs: benchmarks — los resultados de este cambio son de desarrollo y privados (`unicorn-bench-dev`); no se publican.
