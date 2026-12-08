# Benchmarks

Lo medido son pruebas de desarrollo, no resultados definitivos. La medición comparativa con agentes es un pendiente abierto ([index.md](index.md)).

## Dónde está

- **Kit con agentes** (portable, sobre llama.cpp en un commit fijo): [`bench/`](../../bench/README.md). `python bench/run.py --agent <a> --model <m>` corre las 3 variantes (nativo, nativo+Unicorn, solo Unicorn) sin intervención: reintenta, retoma, califica y deja el informe.
- **Bench de desarrollo:** [`bench/dev/`](../../bench/dev/BENCHMARKS.md), con un resumen por medición ([v0.1.2](../../bench/dev/v0.1.2.md), [v0.1.3](../../bench/dev/v0.1.3.md), [v0.2.1](../../bench/dev/v0.2.1.md), [first-hit](../../bench/dev/first-hit.md), [blink](../../bench/dev/blink.md), [multilingue](../../bench/dev/multilingue.md), [visible](../../bench/dev/visible.md), [memoria](../../bench/dev/memoria.md)) y `bench/dev/results/*.csv`.
- **Sin agentes:** `python bench/volume.py` (`--grep`, `--suite`) para el primer acierto; `python bench/visible.py <unicorn.exe>` para la evidencia visible; `unicorn admin eval <queries.json>` calcula R@10, MRR y nDCG@10; `unicorn admin memory-eval` mide la memoria de archivos.
- **Consultas:** públicas en [`tests/fixtures/basic-queries.json`](../../tests/fixtures/basic-queries.json); privadas en `bench/*.local.*`, fuera de git.

## Features de compilación para medir

Código que solo existe en compilaciones de desarrollo. Nunca se activa en `unicorn_build` ni en una release:

- **`test-loopback`** (`unicorn-core`): el cliente web deja pasar 127.0.0.1. Lo activan las pruebas de `unicorn-cli` (`[dev-dependencies]`).
- **`dev-pace`** (`unicorn-core` y `unicorn-cli`): ritmo de la memoria de sesiones. La ausencia cuenta desde **1 min** sin entrada, no 10 (`sessions/pace.rs` `AWAY_AFTER`). Cada corrida agrega a `~/.unicorn/memory/sessions-pace.jsonl` una línea por evento (`start`, `loaded`, `check`, `block`, `round`, `stop`, con `at_ms`; `sessions/trace.rs`). Sin el feature, `trace::trace` es un cuerpo vacío y el registro no está en el binario.

  ```
  cargo build --release -p unicorn-cli --features dev-pace
  target/release/unicorn memory sessions
  ```

  **Prueba corta (10–15 min).** Hay que pausar la tarea programada y usar una carpeta de prueba (`UNICORN_HOME`, con `unicorn.toml` copiado y `max_minutes = 5`):

  | Prueba | Config | Qué hace la persona | Qué mide |
  |---|---|---|---|
  | P1 | `while_away = false` | Lanzar la corrida y no tocar la PC | Carga del modelo y tiempo por bloque |
  | P2 | `while_away = true` | No tocar la PC 12–15 min | Un solo `loaded`; tandas extra sin hueco |
  | P3 | `while_away = true` | Mover el mouse a los ~8 min y anotar la hora | Cuánto tarda el bloque en curso y la liberación (`stop` − `check` < 2 s) |

  La ganancia en una hora se calcula y no hace falta correrla. Hoy son `60 / intervalo efectivo` bloques por hora, según el calendario de la tarea; con la PC inactiva, `3600 / s por bloque`. Los resultados van en [bench/dev/sesiones.md](../../bench/dev/sesiones.md).

## Reglas

- Costo con agentes = suma del contexto en cada turno ≈ (llamadas + 1) · (contexto base + contexto final) / 2. Cada herramienta se compara contra su propia variante nativa, en la misma tanda.
- Se publica todo, también donde Unicorn no gana. Las preguntas web se marcan como no reproducibles.
- Los benchmarks largos se corren solo si el usuario los pide.

## Conclusiones vigentes

- Un turno extra cuesta más que un resultado largo: la meta es que la primera respuesta traiga la evidencia (llama.cpp 71 → 93 % entre los 3 primeros; repo desconocido 39 → 56 %, detrás de grep con 72 %).
- En búsquedas puntuales Unicorn no siempre ahorra; donde más ahorra es en tareas de flujo con varias búsquedas (−18 % de costo con Sonnet en desarrollo y −27 % en reservadas al mejorar la salida).
- Los sinónimos quedan activos por defecto (`eval` léxico R@10 0.80, MRR 0.56 en un repo privado).
- La vía semántica solo reordena lo que el léxico encontró: en 5 de 13 preguntas lo decisivo quedaba fuera del top 30 léxico (pendiente "recall semántico").
