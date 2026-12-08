# Memoria de sesiones · Orden del código de la corrida

Estado del cambio: **done** (2026-12-08). Explore confirmado el 2026-12-08. Implementación autorizada por el usuario el 2026-12-08 («perfecto aplica todo el spec»: pasos 01–07). Archivo autorizado el 2026-12-08 («si archiva»), antes de la prueba manual de Avanzado en el Manager, que queda pendiente.

## Objetivo

Que el código de la corrida de la memoria de sesiones y sus piezas nuevas (tandas, señales, ritmo) se lea simple: archivos con una responsabilidad, funciones cortas, sin duplicación y con tests que no dependan de detalles internos. **Sin cambios de comportamiento**: los tests actuales siguen pasando (los frágiles se reescriben para probar lo mismo) y el JSON que lee el Manager no cambia.

Fuera de alcance: velocidad por bloque (hilos, prioridad, lote de GPU), el resto de la memoria de sesiones (`pipeline`, `topics`, `recall`) y la memoria de archivos.

## Acuerdo (Explore)

Charla del 2026-12-08, después de archivar [sesiones-inactividad](../../archived/2612072245-sesiones-inactividad/spec.md):

- Revisión propia de lo hecho: dos tests frágiles, motivo de fin como texto suelto, `process` largo y una lectura de señales de más.
- Pedido: «analizar bien todo este código nuevo… mejorar a nivel arquitectura/código limpio, separar responsabilidades, no dejar clases o métodos enormes, dividir los problemas y evitar duplicidad… hagamos un spec de mejoras».

## Diagnóstico

| Dónde | Problema | Por qué importa |
|---|---|---|
| `sessions/run.rs` (1.376 líneas; 780 de código) | Un archivo con siete responsabilidades: API pública (`run`, `status`, `last`, `forget_all`, `running`), exploración (`explore`, `fresh`, `pending_since`, `ready_blocks`), plan (`plan`, `take`), tandas (`rounds`), proceso de una tanda (`process`, `may_start`), modelo (`Backend`, `start_llama`, `Model`, `launch`), guardado (`save_block`) e integración de eventos | Cuesta encontrar algo; los tests (600 líneas) mezclan todo |
| `run::process` (~85 líneas) | Recorre el plan, lleva cursor y atascos, decide, mide, registra, aplica la política de fallos, arma la fila del offset y escribe la transacción, y toca `Summary` campo a campo | Demasiadas razones para cambiar |
| `run::rounds` | Calcula `pending` restando contadores de `Summary` antes y después de cada tanda | Aritmética frágil entre dos funciones que se reparten `Summary` |
| `run::launch` y `run::process` | El mismo patrón «leer reloj, hacer, restar» escrito dos veces | Duplicación |
| `run::may_start` | Dos ramas que llaman igual a `pace::may_start`; en la tanda extra lee las señales antes de mirar la opción y el presupuesto | Duplicación y una lectura de más |
| Motivo de fin (`"done"`, `"paced"`, `"failed"`) y `Summary::status` (`"off"`, `"disabled"`, `"idle"`, `"skipped"`, `"done"`) | Textos sueltos | El compilador no controla los casos |
| `run::no_resources` | Llama a `deps.signals` además de las tandas | Los tests cuentan lecturas para simular el regreso |
| Tests de regreso y de minutos | Dependen de **cuántas veces** se leen señales y reloj | Fallan si alguien agrega una lectura, sin error real |
| `system.rs` | 17 `#[cfg]` y `allow(dead_code)` en los lectores: cada función repetida por sistema en el mismo archivo | Se lee mal; mezcla plataformas |
| `sessions/pace.rs` | Junta la decisión (funciones puras) con la medición de desarrollo (`Event`, `trace`, `PACE_LOG`) | Dos responsabilidades |
| `views/Advanced.svelte` | `newInterval`, `newBudget` y `newWhileAway` repiten el mismo patrón de «borrador distinto de lo guardado» | Duplicación (tres copias) |

Lo que **no** se toca: `server.rs` (su `tether` por plataforma ya está aislado en un módulo), `plan` y `take` (puros y testeados; solo cambian de archivo), `Model::extract` y `step_down` (cortos), `schedule.go`.

## Decisiones compartidas

- **Módulos por responsabilidad** dentro de `memory/sessions/`, sin traits ni capas nuevas. Los nombres no chocan con `memory/explore.rs` ni con `memory/batch.rs`.
- **Cada tanda devuelve su resultado** (`Tally`) y quien la llama lo suma a `Summary`: una sola función escribe los contadores.
- **Tipos en vez de textos:** `Stop` (motivo de fin) y `RunStatus` (estado de la corrida). `RunStatus` se serializa en minúsculas: el JSON de `last_run` no cambia y el Manager no se entera.
- **Los tests prueban propiedades, no cantidades de lecturas:** el regreso se simula según los pedidos que recibió el servidor falso; el tope de minutos, con un reloj fijo en el borde.
- **Sin retrocompatibilidad interna:** los nombres privados cambian libremente.

## Continuidad

- `replace` la estructura de `sessions/run.rs` por los módulos del paso 01.
- `replace` los textos de motivo y estado por `Stop` y `RunStatus`; `preserve` el JSON de `last_run` y de `sessions-status`.
- `preserve` el comportamiento: orden del plan, tandas, cesión entre bloques, escalera, transacción por bloque y registro de `dev-pace`.
- Compatibilidad: `not-applicable` (sin cambios de formato).

## Aceptación general

- `cargo test --workspace`, también con `--features unicorn-core/dev-pace`, pasa con los mismos casos. Los dos tests frágiles quedan reescritos y no dependen de la cantidad de lecturas.
- Ningún archivo de `memory/sessions/` nuevo o tocado pasa de ~400 líneas de código (sin tests), y ninguna función de los módulos tocados pasa de ~40 líneas.
- `sessions-status` devuelve el mismo JSON que antes para una corrida igual (test de serialización de `RunStatus`).
- Verificación global de `AGENTS.md`.

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| [01](01-modulos-corrida.md) | `run.rs` dividido: `ready.rs`, `plan.rs`, `model.rs`, `round.rs`; `run.rs` queda con la API y las tandas | — | done |
| [02](02-tanda-limpia.md) | `process` corto con `Tally`, `commit_block` y `timed`; `may_start` sin ramas; `Stop` y `RunStatus` | 01 | done |
| [03](03-tests-robustos.md) | Señales leídas una vez para los recursos; tests de regreso y minutos sin contar lecturas | 02 | done |
| [04](04-system-por-plataforma.md) | `system/` con un archivo por sistema y un solo `cfg` por función | — | done |
| [05](05-pace-y-trace.md) | `pace.rs` solo decide; `trace.rs` mide (`dev-pace`) | 01 | done |
| [06](06-borrador-avanzado.md) | Un solo helper para lo cambiado de la memoria de sesiones en Avanzado | — | done |
| [07](07-docs.md) | Documentación viva con los nombres nuevos | 01–06 | done |

## Verificación (2026-12-08)

- `cargo fmt --all --check` limpio.
- `cargo clippy --workspace --all-targets -- -D warnings` limpio, también con `--features unicorn-core/dev-pace`.
- `cargo test --workspace`: núcleo 539 y CLI e integración, todo ok. Con `dev-pace`, 81 de `sessions`.
- `npm run check` (0 errores) y `npm run build`; `gofmt -l` vacío, `go vet` y `go test` ok.
- **Robustez de los tests (paso 03):** con lecturas extra de `signals` y `clock` metidas a mano en `round::process`, los 17 tests de corrida siguen pasando. Después se quitaron.
- **Tamaños (código sin tests):** `run/mod.rs` 355, `ready.rs` 247, `round.rs` 220, `model.rs` 145, `trace.rs` 86, `pace.rs` 68, `plan.rs` 46. `system/`: de 34 a 86 por archivo. Antes, `run.rs` tenía 780 de código y `system.rs`, 309.

## Diferencias con el plan

- **01:** `run.rs` pasó a `run/mod.rs` + `run/tests.rs` (como `config/`) en vez de `test_support.rs`: los helpers de test solo los usan los tests de corrida, así que no hacía falta compartirlos.
- **01:** `explore` también se partió en `examine`, `news`, `project_of` y `take_all`, con un tipo `News` (fila leída y fila en espera). La clave `pending:<ruta>` estaba escrita dos veces y quedó en `ready::pending_key`. El borrado de estado pasó a `store::clear_state`, sin SQL suelto en la tanda.
- **02:** el tipo de cursor y fallos se llama `Progress`, no `Stalls`. `Outcome` (`Saved`, `Failed`, `Down`) nombra cómo terminó un bloque. `save_block` quedó en `commit_block` (fila y transacción) más `save_notes` (temas).
- **05:** `Signals` y `Round` mantienen su `cfg_attr(... Serialize)` en `pace.rs`, porque los usa el registro.
- **06:** `choice` y `toggleRow` reciben la clave del campo y leen y escriben el borrador ellos mismos (`sessionsValue`), sin pasar valor y callback desde afuera.
- **Prueba manual en el Manager** (paso 06): pendiente, la corre el usuario.

## Cierre (2026-12-08)

- Sin cambios de comportamiento: los mismos tests de corrida (17), más el de nombres JSON de `RunStatus`, el de `Progress` y el de tiempos medidos con el reloj.
- Docs al día: `memoria.md` (mapa de módulos de la corrida), `benchmarks.md`, `estado.md` y `AGENTS.md` (`system/`).
- Pendiente: probar en el Manager que las tres opciones de sesiones en Avanzado se guardan y se descartan.
