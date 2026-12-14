# Benchmarks

Hoy no hay una suite vigente para medir con agentes. La anterior se quitó porque sus corridas quedaron parciales y no permitían comparar.

**Los resultados de esta nota son antiguos, de versiones anteriores.** Los cambios grandes de la serie v0.5.x (salida adaptativa, `recall` por puntos, exclusiones) los dejaron desactualizados: sirven de referencia, no describen cómo rinde Unicorn hoy. Hay que replantear qué se mide y cómo ([pendiente](index.md#pendientes-abiertos)).

## Features de compilación para medir

Código que solo existe en compilaciones de desarrollo. Nunca va en una release: `unicorn_build --package` las rechaza y `release.yml` no las pasa.

- **`test-loopback`** (`unicorn-core`): el cliente web deja pasar 127.0.0.1. Lo activan las pruebas de `unicorn-cli` (`[dev-dependencies]`); los scripts de build no la ofrecen.
- **`dev-log`** (`unicorn-core` y `unicorn-cli`; `unicorn_build --dev-log` o `--debug`): registro de diagnóstico (`devlog/`) en `~/.unicorn/logs/dev.jsonl`, una línea JSON por evento con `at_ms`, `pid`, `ms` (desde el arranque del proceso), `proc`, `area` y `event`. Áreas: `process` (`start`, `end`, `error`, `panic`), `run`, `hook` ([hook.md](hook.md#diagnóstico-con-dev-log)), `engine`, `neural`, `net`, `config` y `sessions` (`unreadable`, `start`, `loaded`, `check`, `block`, `round`, `stop`). Guarda comandos, entradas y rutas completas: es solo para probar. A los 5 MB rota al primer `dev.old<N>.jsonl` libre y nunca borra ([estado.md](estado.md)). Sin la feature, `dev_log!` no deja código ni textos en el binario, y `--version` no lleva `+dev-log`.
- **`dev-pace`** (`unicorn-core` y `unicorn-cli`; `unicorn_build --dev-pace`): solo el ritmo de la memoria de sesiones: la ausencia cuenta desde **1 min** sin entrada, no 10 (`sessions/pace.rs` `AWAY_AFTER`). Para ver la corrida paso a paso, junto con `dev-log`:

  ```
  ./unicorn_build.ps1 --core --dev-pace --dev-log
  out/unicorn memory sessions
  ```

  **Prueba corta (10–15 min).** Hay que pausar la tarea programada y usar una carpeta de prueba (`UNICORN_HOME`, con `unicorn.toml` copiado y `max_minutes = 5`):

  | Prueba | Config | Qué hace la persona | Qué mide |
  |---|---|---|---|
  | P1 | `while_away = false` | Lanzar la corrida y no tocar la PC | Carga del modelo y tiempo por bloque |
  | P2 | `while_away = true` | No tocar la PC 12–15 min | Un solo `loaded`; tandas extra sin hueco |
  | P3 | `while_away = true` | Mover el mouse a los ~8 min y anotar la hora | Cuánto tarda el bloque en curso y la liberación (`stop` − `check` < 2 s) |

  La ganancia en una hora se calcula y no hace falta correrla. Hoy son `60 / intervalo efectivo` bloques por hora, según el calendario de la tarea; con la PC inactiva, `3600 / s por bloque`. Los [resultados anteriores](#resultados-antiguos) son históricos; los nuevos se anotan en el spec que los pida.

## Reglas

- Costo con agentes = suma del contexto en cada turno ≈ (llamadas + 1) · (contexto base + contexto final) / 2. Cada herramienta se compara contra su propia variante nativa, en la misma tanda.
- Se publica todo, también donde Unicorn no gana. Las preguntas web se marcan como no reproducibles.
- Los benchmarks largos se corren solo si el usuario los pide.

## Resultados antiguos

De versiones anteriores; hay que volver a medirlos antes de apoyar una decisión en ellos.

- Un turno extra cuesta más que un resultado largo: la meta es que la primera respuesta traiga la evidencia (llama.cpp 71 → 93 % entre los 3 primeros; repo desconocido 39 → 56 %, detrás de grep con 72 %).
- En búsquedas puntuales Unicorn no siempre ahorra; donde más ahorra es en tareas de flujo con varias búsquedas (−18 % de costo con Sonnet en desarrollo y −27 % en reservadas al mejorar la salida).
- Los sinónimos quedan activos por defecto (`eval` léxico R@10 0.80, MRR 0.56 en un repo privado).
- La vía semántica solo reordena lo que el léxico encontró: en 5 de 13 preguntas lo decisivo quedaba fuera del top 30 léxico (pendiente "recall semántico").

Las mediciones de las que salen esta nota y las que enlazan acá están solo en el historial de Git: `git show a5e8afe:bench/archive/dev/<archivo>`, con `BENCHMARKS.md`, `blink.md`, `memoria.md`, `multilingue.md` y `sesiones.md`.
