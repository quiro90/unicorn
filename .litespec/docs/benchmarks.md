# Benchmarks

Lo medido son pruebas de desarrollo, no resultados definitivos. La medición comparativa con agentes es un pendiente abierto ([index.md](index.md)).

## Dónde está

- **Suite:** [bench/general](../../bench/general/README.md). El mismo agente y modelo resuelven ocho casos, cada uno en dos perfiles aislados: sin Unicorn y con Unicorn. Siete son chicos y el octavo, G1, recorre Godot. [bench/MEDIR.md](../../bench/MEDIR.md) es el prompt que se le pasa al agente (Codex CLI, Claude Code, MiniMax Code u OpenCode) para que corra todo solo, sin desinstalar Unicorn. El adaptador de OpenCode ya se validó con un modelo real (el control de cada variante cierra); Claude Code y MiniMax siguen sin validarse.
- **Medición parcial con OpenCode:** la corrida `2026-12-09_13-54-53Z_opencode_nvidia-mistralai-mistral-large-4-1t-a52b_cy25axz4` dejó 15 de 16 intentos: 3 comparables válidos (F1, F2 y W2 con Unicorn) y el resto inválidos por timeout o límite de llamadas con `--timeout 900`. El análisis, con las propuestas y las conclusiones, está en [analisis observaciones minimax code minimax M3.1 flash.md](../../analisis%20observaciones%20minimax%20code%20minimax%20M3.1%20flash.md). La medición completa de los 8 queda pendiente de repetir con un límite por sesión mayor.
- **Corridas:** fuera del checkout, en `C:\unicorn-bench` (Windows) o `~/unicorn-bench` (`bench/general/paths.py`): `runs/<fecha UTC>_<agente>_<modelo>_<id>/`, con el corpus y los perfiles en `unicorn-bench/corpus/<corrida>/` y `unicorn-bench/profiles/<corrida>/`, que `clean.py` borra. La carpeta de la corrida queda denegada dentro del sandbox. Claude Code, MiniMax y OpenCode usan el login de siempre, con su configuración personal apagada por flags. Codex usa un login aislado, que se hace una vez por equipo en `unicorn-bench/codex-auth/`. El resumen de cada corrida (tablas y observaciones del agente) queda en el repo, en `bench/resultados/<corrida>.md`.
- **Legitimidad:** un control por variante al inicio de la corrida.
  - Lee un testigo dentro del corpus (con `unicorn cat` en el perfil con Unicorn) y debe fallar al leer uno de afuera.
  - En el perfil nativo, cualquier rastro de hook, skill o Unicorn invalida la variante.
  - El perfil con Unicorn carga la guía versionada como instrucciones de sistema, sin hooks.
  - Ambos perfiles de Codex desactivan los plugins y su catálogo remoto. La auditoría admite los archivos de su caché residual solo con ambas opciones desactivadas y sigue verificando el resto del perfil y el corpus (`bench/general/profiles.py`).
  - La auditoría busca instrucciones heredadas de Codex, Claude Code y OpenCode en las carpetas padre.
  - El cliente externo escribe en su directorio de caso (el runtime entra a él al arrancar y el sandbox de Windows lo rechaza con EPERM en solo lectura). Por eso, después de cada tarea el runner comprueba que el material medido siga igual: si el cliente lo alteró, el intento queda inválido.
  - Los permisos del sandbox de Windows van con el separador del sistema y conceden la raíz de trabajo en lectura: en formato POSIX el sandbox no resuelve las rutas, y con `:root = "deny"` ningún directorio se puede abrir. El material de los otros casos y de la otra variante queda denegado en cada perfil.
- **Informe:** `RUN/report.md` y JSON por caso, variante e intento: calidad, llamadas, caracteres de salida, tiempos separados y hashes. W1, W2 y G1 piden revisión humana con `review.py`. No se generaliza a partir de una pasada.
- **Costo:** una corrida completa son 18 sesiones: 2 controles y 16 tareas. La de G1 es la más cara. El preflight no llama a ningún modelo. La suite offline usa un cliente simulado.
- **Histórico:** el kit anterior y sus mediciones están en el historial de Git, bajo `bench/archive/`, en el commit `a5e8afe`.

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
