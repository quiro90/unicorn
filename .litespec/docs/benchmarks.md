# Benchmarks

Lo medido son pruebas de desarrollo, no resultados definitivos. La medición comparativa con agentes es un pendiente abierto ([index.md](index.md)).

## Dónde está

- **Suite actual:** [bench/general](../../bench/general/README.md), siete usos generales en dos perfiles del mismo agente/modelo. Python 3.11+, Codex CLI automático o paquetes manuales para otros clientes. Escenarios, perfiles e informes se generan fuera del checkout; la rúbrica y las soluciones quedan fuera del sandbox del agente.
- **Entrada e histórico:** [bench](../../bench/README.md) y [archivo](../../bench/archive/ARCHIVE.md). Los 166 archivos versionados anteriores están en archive; CSV e informes originales se conservan. Clones y privados siguen donde estaban. El histórico no alimenta la suite nueva.
- **Ejecución:** `python bench/general/run.py --agent codex --model MODELO --case F1 --preflight` comprueba localmente. `--verify-profiles --allow-credit` ejecuta controles reales; `--resume R --allow-credit` mide y `--retry-invalid` conserva intentos previos. Para preparar las siete, omitir `--case`. Autenticación aislada en keyring, sin copiar claves. Ver comandos completos en el README de la suite.
- **Aislamiento:** la lectura de control exige terminal nativa limpia, lectura explícita por Unicorn en el perfil habilitado y denegación de una lectura externa. Un hook/skill filtrado o sandbox no verificable invalida el intento. En Windows, el modo unelevated no soporta las denegaciones requeridas; se necesita MXC o sandbox elevado provisionado. No se toca el perfil personal.
- **Informe:** `R/report.md` y JSON por caso/variante/intento, con hashes, respuesta/citas, calidad, tiempo de preparación/control/respuesta, llamadas y caracteres observables. Las citas web y formulaciones equivalentes requieren revisión; `review.py` registra una decisión humana sin reemplazar evidencia. No se generaliza a partir de una pasada.
- **Costo y tiempo:** preflight no llama un modelo. Las lecturas de control y corridas Codex reales consumen crédito y pueden superar un minuto: solo las lanza la persona con autorización explícita. La suite offline no usa red ni crédito, pero también puede superar un minuto creando documentos. No hay descargas automáticas.
- **Desarrollo:** [mediciones anteriores](../../bench/archive/dev/BENCHMARKS.md). Los comandos históricos ahora usan `python bench/archive/...`; los corpus locales continúan en `bench/llama.cpp` y `bench/work`.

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

  La ganancia en una hora se calcula y no hace falta correrla. Hoy son `60 / intervalo efectivo` bloques por hora, según el calendario de la tarea; con la PC inactiva, `3600 / s por bloque`. Los resultados van en [bench/archive/dev/sesiones.md](../../bench/archive/dev/sesiones.md).

## Reglas

- Costo con agentes = suma del contexto en cada turno ≈ (llamadas + 1) · (contexto base + contexto final) / 2. Cada herramienta se compara contra su propia variante nativa, en la misma tanda.
- Se publica todo, también donde Unicorn no gana. Las preguntas web se marcan como no reproducibles.
- Los benchmarks largos se corren solo si el usuario los pide.

## Conclusiones vigentes

- Un turno extra cuesta más que un resultado largo: la meta es que la primera respuesta traiga la evidencia (llama.cpp 71 → 93 % entre los 3 primeros; repo desconocido 39 → 56 %, detrás de grep con 72 %).
- En búsquedas puntuales Unicorn no siempre ahorra; donde más ahorra es en tareas de flujo con varias búsquedas (−18 % de costo con Sonnet en desarrollo y −27 % en reservadas al mejorar la salida).
- Los sinónimos quedan activos por defecto (`eval` léxico R@10 0.80, MRR 0.56 en un repo privado).
- La vía semántica solo reordena lo que el léxico encontró: en 5 de 13 preguntas lo decisivo quedaba fuera del top 30 léxico (pendiente "recall semántico").
