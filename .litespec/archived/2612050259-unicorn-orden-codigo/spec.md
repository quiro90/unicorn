# Unicorn · Orden del código Rust y docs al día

Estado del cambio: **done** (2026-12-05). Implementación autorizada («Aplicá todo»); archivo autorizado («Sí, archivá»).

## Objetivo

Dejar `crates/unicorn-core` y `crates/unicorn-cli` más ordenados y livianos **sin cambiar el comportamiento**: borrar código muerto, juntar duplicaciones, poner cada helper en su módulo, evitar trabajo repetido en el camino caliente y corregir `.litespec/docs` para que diga lo que hace el código (mínima, en micro notas, para IA). No es una refactorización profunda: nada de capas, traits ni APIs nuevas "por si acaso".

## Acuerdo

- Pedido (2026-12-05): «analizar el código de Rust… mejoras y optimizaciones, no una refactorización profunda, evitar duplicaciones, organizar, buenas prácticas; no cambiar el comportamiento. Verificar `.litespec/docs`: mínima funcional, micro archivos sin exagerar, optimizada para la IA, el código es la fuente de verdad». Tras el análisis (4 revisiones de solo lectura con líneas verificadas): «Sí, proponé el spec». Explore queda confirmado por el pedido explícito.
- Implementación: **autorizada, pasos 01–06** («Aplicá todo», 2026-12-05). Archivo: **autorizado** («Sí, archivá», 2026-12-05).

## Decisiones y límites

- **Continuidad:** `preserve` en toda la salida de `unicorn` (búsqueda, `web`, hook, `stats`, `admin`, `memory`), los formatos en disco y los argumentos de la CLI; `replace` solo en la estructura interna (módulos, helpers, visibilidad). Compatibilidad `required` con el Manager (Go) que llama a `unicorn` y lee su salida. Borrado autorizado de código muerto sin consumidores (lista en el paso 01).
- **Fuera de alcance: el trabajo en curso de [memoria de sesiones](../../specs/2612041421-unicorn-memoria-sesiones/spec.md)** (sin commitear): no se tocan `memory/sessions/**`, `cli/src/sessions_eval.rs` ni el lector de `memory/history.rs`. En `admin.rs`, `main.rs`, `memory/mod.rs` y `history.rs` hay cambios sin commitear de ese trabajo: se editan solo las líneas que pide un paso y se conserva lo demás. Lo que se encontró ahí va a "Para el spec de sesiones".
- Un helper compartido va al módulo de más abajo que ya existe (`tokenize`, `tokens`, `exec`, `walk`, `chunk`, `semantic`, `index`); no se crean módulos nuevos salvo la división de `run/builtin.rs` (paso 05).
- Optimizar solo cuando no cambia el resultado: mismo orden y mismos bytes de salida.

## Verificación global

- Antes del paso 01, **línea base de salida**: con build debug y `UNICORN_HOME` temporal, guardar en `bench/dev/orden.local.out/antes/` (ignorado por `bench/**/*.local.*`) la salida de un set fijo de comandos sobre un corpus fijo (este repo en `023ed0d`; lista en el paso 01). Después de cada paso, repetir en `despues/` y comparar: tiene que dar igual byte a byte, salvo tiempos y estadísticas. Cuesta segundos; no hay benchmarks largos.
- En cada paso: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`. Go/npm solo si un paso cambia algo que el Manager consume (no está previsto).

**Aceptación global:** las salidas de la línea base no cambian, los tests y clippy pasan, el código muerto listado ya no está, cada duplicación listada vive en un solo lugar y cada afirmación de `.litespec/docs` coincide con el código.

**Evidencia global (2026-12-05, árbol de trabajo con todos los pasos):**
- `cargo fmt --all --check` ok y `cargo clippy --workspace --all-targets -- -D warnings` sin avisos.
- `cargo test --workspace`: 385 + 19 + 17 + 8 ok.
- Línea base: 21 salidas `IGUAL` byte a byte.
- Tiempo: antes 16,1 s, después 13,3 s (paso 04).
- Go y npm no se corrieron: ningún paso tocó `installer/`.

Lo que no se cubrió:
- Con el motor semántico activo: la línea base corre sin modelos. Los cambios en `neural.rs` (`installed(&cfg)`, `row_models`, `measure_windows`) están cubiertos solo por los tests unitarios.
- La web real: se probó solo con servidores locales.
- `run::related::tests::a_definition_query_counts_its_callers` es frágil desde antes (plazo de 400 ms).

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| 01 | [Código muerto, visibilidad, literales y comentarios](01-limpieza.md) | — | done |
| 02 | [Helpers compartidos en el núcleo](02-helpers-nucleo.md) | 01 | done |
| 03 | [CLI: lógica al núcleo y funciones cortas](03-cli.md) | 01 | done |
| 04 | [Trabajo repetido en el camino caliente](04-camino-caliente.md) | 02 | done |
| 05 | [Archivos y funciones largas](05-organizacion.md) | 02, 03, 04 | done |
| 06 | [Docs al día y reorganizadas](06-docs.md) | 01–05 | done |

## Para el spec de sesiones (no se hace acá)

Hallado en la revisión, para aplicar cuando ese trabajo se estabilice:
- `history.rs:103-122` y `sessions/transcript.rs:66-83` duplican el lector incremental (offset, cortar en `\n`, `first_cwd`, saltear `{"type":"api-request`): un helper en `history` y `first_cwd` vuelve a privado.
- Clones de subárboles JSON por línea: `history.rs:213,239`, `transcript.rs:165,178`.
- Quitar bloques con etiqueta tres veces: `transcript.rs:206`, `ops.rs:633`, `extract.rs:226`.
- Coseno propio en `segment.rs:169` (usar `semantic::dot` del paso 02); mezcla vector+léxico y `SEMANTIC_WEIGHT = 0.7` repetidos en `segment.rs:148` y `notes.rs:109`.
- CSV: `csv_cell` (`sessions/eval.rs:579`) copiado en `notes.rs:168`; `evaluate` (99 líneas) y conteo de respuestas copiado en `run_markdown`/`ask`.
- Cliente `ureq` local armado en `llm.rs:63` (en cada `ask`) y `server.rs:76`; `unsafe` sin comentario SAFETY en `server.rs:113`; `fake_server` a `test_util.rs`.
- Submódulos `pub` de `sessions/mod.rs` que el CLI no usa → privados; `UNICORN_LINES` (`transcript.rs:57`) repite prefijos de pies de otros módulos.
- Comentario de `memory/mod.rs:4` («sin texto de conversaciones») ya no vale con sesiones.

## Cierre

- **Resultado:** los seis pasos están hechos y la salida no cambió (evidencia global, arriba). Lo que no se hizo y por qué está en cada paso.
- **Docs:** se actualizaron en el paso 06 y al cerrar.
  - Notas nuevas: [hook.md](../../docs/hook.md) y [reduccion.md](../../docs/reduccion.md), enlazadas desde [index.md](../../docs/index.md) y `AGENTS.md`.
  - Notas corregidas: [cli](../../docs/cli.md), [busqueda](../../docs/busqueda.md), [semantica](../../docs/semantica.md), [fuentes](../../docs/fuentes.md), [memoria](../../docs/memoria.md) (`memory::eval::render`, `index::os_home`), [estado](../../docs/estado.md) e [instalador](../../docs/instalador.md).
- **Conciliado:**
  - `memory::forget_all` se adelantó al paso 02.
  - La línea base corre con `orden.local.sh`, no con `.ps1`.
  - `instalador.md` queda en 104 líneas, un poco más que el tope de unas 90.
- **Limitaciones:** la línea base no corre con el motor semántico ni contra la web real; el test `a_definition_query_counts_its_callers` es frágil desde antes.
- **Para seguir:** el spec de memoria de sesiones tiene un puntero a "Para el spec de sesiones".
- Cierre: **closed** (2026-12-05).
