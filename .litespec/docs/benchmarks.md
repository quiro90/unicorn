# Benchmarks

Hoy no hay una suite vigente para medir con agentes. La anterior se quitó porque sus corridas quedaron parciales y no permitían comparar.

**Los resultados de esta nota son antiguos, de versiones anteriores.** Los cambios grandes de la serie v0.5.x (salida adaptativa, exclusiones) los dejaron desactualizados: sirven de referencia, no describen cómo rinde Unicorn hoy. Hay que replantear qué se mide y cómo ([pendiente](index.md#pendientes-abiertos)).

## Features de compilación para medir

Código que solo existe en compilaciones de desarrollo. Nunca va en una release: `unicorn_build --package` las rechaza y `release.yml` no las pasa.

- **`dev-log`** (`unicorn-core` y `unicorn-cli`; `unicorn_build --dev-log` o `--debug`): registro de diagnóstico (`devlog/`) en `~/.unicorn/logs/dev.jsonl`, una línea JSON por evento con `at_ms`, `pid`, `ms` (desde el arranque del proceso), `proc`, `area` y `event`. Áreas: `process` (`start`, `end`, `error`, `panic`), `run`, `hook` ([hook.md](hook.md#diagnóstico-con-dev-log)), `engine`, `neural` y `config`. Guarda comandos, entradas y rutas completas: es solo para probar. A los 5 MB rota al primer `dev.old<N>.jsonl` libre y nunca borra ([estado.md](estado.md)). Sin la feature, `dev_log!` no deja código ni textos en el binario, y `--version` no lleva `+dev-log`.

## Reglas

- Costo con agentes = suma del contexto en cada turno ≈ (llamadas + 1) · (contexto base + contexto final) / 2. Cada herramienta se compara contra su propia variante nativa, en la misma tanda.
- Se publica todo, también donde Unicorn no gana.
- Los benchmarks largos se corren solo si el usuario los pide.

## Resultados antiguos

De versiones anteriores; hay que volver a medirlos antes de apoyar una decisión en ellos.

- Un turno extra cuesta más que un resultado largo: la meta es que la primera respuesta traiga la evidencia (llama.cpp 71 → 93 % entre los 3 primeros; repo desconocido 39 → 56 %, detrás de grep con 72 %).
- En búsquedas puntuales Unicorn no siempre ahorra; donde más ahorra es en tareas de flujo con varias búsquedas (−18 % de costo con Sonnet en desarrollo y −27 % en reservadas al mejorar la salida).
- Los sinónimos quedan activos por defecto (`eval` léxico R@10 0.80, MRR 0.56 en un repo privado).
- La vía semántica solo reordena lo que el léxico encontró: en 5 de 13 preguntas lo decisivo quedaba fuera del top 30 léxico (pendiente "índice semántico").

Las mediciones de las que salen esta nota y las que enlazan acá están solo en el historial de Git: `git show a5e8afe:bench/archive/dev/<archivo>`, con `BENCHMARKS.md`, `blink.md`, `memoria.md` y `multilingue.md`.
