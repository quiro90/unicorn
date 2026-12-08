# Memoria de sesiones · Seguir procesando mientras la PC está inactiva

Estado del cambio: **done** (2026-12-08). Explore confirmado el 2026-12-07. Implementación autorizada por el usuario el 2026-12-07 («si aplicalo»: pasos 01–05 y 07). Prueba real (paso 06) el 2026-12-08. Archivo autorizado el 2026-12-08 («archiva el spec esta todo OK»).

## Objetivo

Que la primera carga de la memoria de sesiones (mucho historial pendiente) termine antes, sin que la PC pierda fluidez cuando la persona la usa:

1. **Encadenar tandas mientras la persona no está:** al terminar la tanda normal, si la PC lleva un rato sin entrada, está enchufada y quedan bloques listos, la corrida sigue con otra tanda **con el mismo `llama-server` cargado** (sin esperar al próximo disparo ni recargar el modelo).
2. **Ceder sin cortar:** al volver la persona, el bloque en curso termina y se guarda; no empieza otro y la corrida cierra `llama-server`. Nunca se corta un bloque a la mitad.
3. **Que `llama-server` no sobreviva a su corrida** y que la tarea de Windows no corte la corrida.
4. **Medir en pruebas cortas (10–15 min)** con un *feature* de compilación (`dev-pace`) cuyo código no entra en la compilación normal.
5. **Opción en el Manager:** Avanzado › Memoria, «Seguir procesando cuando no uso la PC» (activada por defecto).

Fuera de alcance: prioridad de CPU, cantidad de hilos y flags de GPU (no cambian); cortar un bloque en curso; la descarga de Gemma; la memoria de archivos.

## Acuerdo (Explore)

Charla del 2026-12-07, sobre [Revision-tecnica-Gemma-inactividad.docx](../../../Revision-tecnica-Gemma-inactividad.docx) y el código:

- Lo que más demora la primera carga es el **tiempo muerto**: cortes por tope, espera al próximo disparo (`IgnoreNew` + intervalo de 15 min) y recarga del modelo de 5,5 GB por corrida. Con la PC ociosa, Below Normal ya obtiene casi toda la CPU libre: subir a Normal no acelera, y en Linux (`Nice=10` del servicio + `nice -n 10` = 19) no se puede volver a subir sin privilegios.
- Matar `llama-server` a mitad de un bloque es seguro para los datos (`save_block` es una transacción), pero pierde el bloque y `backend.crashed()` lo tomaría como caída de GPU (`step_down` baja la calibración para siempre). Se descartó: **dos estados**, «quieto» (entre bloques: puede parar) y «ejecutando» (un bloque en curso: no se toca).
- Al volver, la PC queda igual que hoy durante una tanda normal (misma prioridad, mismos hilos) hasta terminar el bloque en curso (~3–4 min en GPU integrada o CPU); hoy sigue hasta el final de la tanda (30 min).
- «Las pruebas deben ser breves, 10 o 15 min… un flag que luego los códigos de medición no se compilan (lo documentás)… reutilizá lo de `test-loopback`».
- «Todo se implementa de 0 sin retrocompatibilidad ni legacy… arquitectura limpia, SOLID… no repetir métodos, responsabilidades únicas».

## Decisiones compartidas

- **Señal de ausencia** (`system::idle_seconds`, `system::power`): ausente = sin entrada en la sesión del usuario durante `AWAY_AFTER` (10 min; 1 min con `dev-pace`) **y** `Power::Ac`. Señal desconocida, batería o error → presente (se comporta como hoy). No se usa la carga de CPU (evita confundir el consumo propio con actividad externa).
- **Admisión solo entre bloques:** la decisión de empezar otro bloque se toma antes de cada bloque, nunca durante. No hay hilo vigilante.
- **Tanda base sin cambios:** la primera tanda de cada corrida respeta `max_blocks` y `max_minutes` como hoy, esté o no la persona. Las tandas extra solo existen si `while_away` está activo y la persona está ausente.
- **Finita:** las tandas extra terminan al volver la persona, al vaciarse lo listo, ante cualquier bloque fallido o al cumplirse `AWAY_BUDGET` (2 h desde el inicio de la corrida). La siguiente tarea programada retoma.
- **Responsabilidades:** `system.rs` mide (sin decidir); `sessions/pace.rs` decide (funciones puras); `run.rs` orquesta; `server.rs` controla el proceso hijo. El Manager solo programa y guarda la opción.
- **Prioridad, hilos y GPU** quedan como están. Cambiarlos sería otro spec, solo si la medición lo justifica (ver paso 06).

## Continuidad

- `replace` `system::battery` por `system::power` (`Power::{Ac, Battery(u8), Unknown}`); `Deps::battery` por `Deps::signals` (sin compatibilidad).
- `extend` `run::Summary` con `extra_rounds`, `load_ms` y `blocks_ms`; `[sessions]` con `while_away` (bool, `true`).
- `replace` el `ExecutionTimeLimit` de la tarea de Windows (`PT10M`, sin commitear) por uno mayor que la corrida más larga posible.
- `preserve` `plan`, el orden recientes/atrasados, la escalera de calibración, `step_down` y la transacción por bloque.
- Compatibilidad: `not-applicable` (`last_run` es estado interno; se descarta el viejo).

## Aceptación general

- Con señales falsas «ausente», una corrida con más bloques listos que `max_blocks` encadena tandas con **un solo arranque** del backend y procesa todo lo listo (test).
- Con señales que pasan a «presente» después del bloque N, la corrida guarda N bloques, no empieza el N+1 y nunca llama a `step_down` (test).
- Sin `while_away`, o con señal desconocida, batería o error, la corrida es la de hoy (test).
- En Windows y Linux, `llama-server` termina si muere su corrida (test de integración por SO donde se pueda; si no, verificación manual).
- `cargo build -p unicorn-cli` (sin feature) no contiene el registro de medición; `cargo test -p unicorn-core --features dev-pace` pasa.
- Pruebas cortas del paso 06 corridas por el usuario, con resultados en `bench/dev/sesiones.md`.
- Verificación global de `AGENTS.md` (cargo fmt/clippy/test, frontend check/build, gofmt/vet/test).

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| [01](01-proceso-seguro.md) | `llama-server` no sobrevive a su corrida; límite de la tarea de Windows coherente | — | done |
| [02](02-senales.md) | `system::power` y `system::idle_seconds` en Windows, Linux y macOS | 01 (`libc` en Linux) | done |
| [03](03-tandas.md) | Corrida en tandas con el modelo cargado y admisión entre bloques | 02 | done |
| [04](04-opcion-manager.md) | `[sessions] while_away` y su opción en Avanzado › Memoria | 03 | done |
| [05](05-medicion-dev-pace.md) | Feature `dev-pace`: umbral corto y registro de eventos, documentado | 03 | done |
| [06](06-pruebas-cortas.md) | Pruebas de 10–15 min y extrapolación a una hora | 01–05 | done (P3 real de 48 min; P1 y P2 cubiertas por la tanda base y la extra de esa misma corrida) |
| [07](07-docs.md) | Documentación viva al día | 01–05 | done |

## Verificación (2026-12-07)

- `cargo fmt --all --check` limpio.
- `cargo clippy --workspace --all-targets -- -D warnings` limpio, también con `--features unicorn-core/dev-pace`.
- `cargo test --workspace`: núcleo 536 y CLI e integración, todo ok. Con `dev-pace`, los 75 de `sessions::` (incluido el registro).
- `installer/frontend`: `npm run check` (0 errores) y `npm run build` ok. `gofmt -l` vacío, `go vet` y `go test` ok.
- Los bindings TS regenerados con `wails3 generate bindings` también traen tipos de otros cambios de Go sin commitear (`DataGroup`, `NextStep`, `Result`).

## Diferencias con el plan

- **03:** sin `enum End`. `run::rounds` repite tandas y devuelve el motivo de fin (`done`, `paced`, `failed`) para `pace::trace`. Un fallo corta las tandas extra porque se mira `summary.failed`, y la tanda base cortada por `max_minutes` también sigue con tandas extra si la persona no está.
- **03:** `Model::start` y `step_down` comparten `launch`, que mide y registra cada arranque.
- **01:** el test del job object corre en Windows. `PR_SET_PDEATHSIG` (Linux) no tiene test automático: queda «Sin verificar» en `memoria.md`.
- **05:** no se compiló la release para buscar `sessions-pace` en el binario: `PACE_LOG` y el cuerpo de `trace` solo existen con el feature, así que sin él no pueden estar.

## Cierre (2026-12-08)

- **Prueba real (P3, 48 min,** [bench/dev/sesiones.md](../../../bench/dev/sesiones.md#ritmo-y-ausencia-2026-12-08-dev-pace-p3)**):** 17 bloques con un solo arranque del modelo, 0 fallidos y ~24 bloques/h con la PC inactiva, contra ~16/h de la tarea sola: **~1,5×**. Al volver la persona, terminó el bloque en curso y cerró `llama-server` enseguida.
- **Docs al día:** `memoria.md` (tandas, señales, `tether`, resultado medido), `instalador.md`, `cli.md`, `benchmarks.md` (features `test-loopback` y `dev-pace`) y `estado.md`.
- **Límites:** las señales de Linux y macOS y `PR_SET_PDEATHSIG` quedan «Sin verificar» en `memoria.md`. Cada bloque no es más rápido: eso sería otro spec (hilos, prioridad, lote de GPU).
