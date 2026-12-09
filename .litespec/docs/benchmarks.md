# Benchmarks

Lo medido son pruebas de desarrollo, no resultados definitivos. La medición comparativa con agentes es un pendiente abierto ([index.md](index.md)).

## Dónde está

- **Suite:** [bench/general](../../bench/general/README.md). El mismo agente y modelo resuelven ocho casos, cada uno en dos perfiles aislados: sin Unicorn y con Unicorn. Siete son chicos y el octavo, G1, recorre Godot. [bench/MEDIR.md](../../bench/MEDIR.md) es el prompt que se le pasa al agente (Codex CLI, Claude Code, MiniMax Code u OpenCode) para que corra todo solo, sin desinstalar Unicorn. Los adaptadores de Claude Code, MiniMax y OpenCode todavía no se validaron con un modelo real.
- **Corridas:** fuera del checkout, en `unicorn-bench/runs/<fecha UTC>_<agente>_<modelo>_<id>/`, con el corpus y los perfiles en `unicorn-bench/corpus/<corrida>/` y `unicorn-bench/profiles/<corrida>/`, que `clean.py` borra. La carpeta de la corrida queda denegada dentro del sandbox. Claude Code, MiniMax y OpenCode usan el login de siempre, con su configuración personal apagada por flags. Codex usa un login aislado, que se hace una vez por equipo en `unicorn-bench/codex-auth/`.
- **Legitimidad:** un control por variante al inicio de la corrida.
  - Lee un testigo dentro del corpus (con `unicorn cat` en el perfil con Unicorn) y debe fallar al leer uno de afuera.
  - En el perfil nativo, cualquier rastro de hook, skill o Unicorn invalida la variante.
  - El perfil con Unicorn carga la guía versionada como instrucciones de sistema, sin hooks.
  - La auditoría busca instrucciones heredadas de Codex, Claude Code y OpenCode en las carpetas padre.
  - El cliente externo escribe en su directorio de caso (el runtime entra a él al arrancar y el sandbox de Windows lo rechaza con EPERM en solo lectura). Por eso, después de cada tarea el runner comprueba que el material medido siga igual: si el cliente lo alteró, el intento queda inválido.
  - Los permisos del sandbox de Windows van con el separador del sistema y conceden la raíz de trabajo en lectura: en formato POSIX el sandbox no resuelve las rutas, y con `:root = "deny"` ningún directorio se puede abrir. El material de los otros casos y de la otra variante queda denegado en cada perfil.
- **Informe:** `RUN/report.md` y JSON por caso, variante e intento: calidad, llamadas, caracteres de salida, tiempos separados y hashes. W1, W2 y G1 piden revisión humana con `review.py`. No se generaliza a partir de una pasada.
- **Costo:** una corrida completa son 18 sesiones: 2 controles y 16 tareas. La de G1 es la más cara. El preflight no llama a ningún modelo. La suite offline usa un cliente simulado.
- **Histórico:** el kit anterior y sus mediciones están en el historial de Git, bajo `bench/archive/`, en el commit `a5e8afe`.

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

  La ganancia en una hora se calcula y no hace falta correrla. Hoy son `60 / intervalo efectivo` bloques por hora, según el calendario de la tarea; con la PC inactiva, `3600 / s por bloque`. Los resultados históricos están en `bench/archive/dev/sesiones.md` (`a5e8afe`); los nuevos se anotan en el spec que los pida.

## Reglas

- Costo con agentes = suma del contexto en cada turno ≈ (llamadas + 1) · (contexto base + contexto final) / 2. Cada herramienta se compara contra su propia variante nativa, en la misma tanda.
- Se publica todo, también donde Unicorn no gana. Las preguntas web se marcan como no reproducibles.
- Los benchmarks largos se corren solo si el usuario los pide.

## Conclusiones vigentes

- Un turno extra cuesta más que un resultado largo: la meta es que la primera respuesta traiga la evidencia (llama.cpp 71 → 93 % entre los 3 primeros; repo desconocido 39 → 56 %, detrás de grep con 72 %).
- En búsquedas puntuales Unicorn no siempre ahorra; donde más ahorra es en tareas de flujo con varias búsquedas (−18 % de costo con Sonnet en desarrollo y −27 % en reservadas al mejorar la salida).
- Los sinónimos quedan activos por defecto (`eval` léxico R@10 0.80, MRR 0.56 en un repo privado).
- La vía semántica solo reordena lo que el léxico encontró: en 5 de 13 preguntas lo decisivo quedaba fuera del top 30 léxico (pendiente "recall semántico").
