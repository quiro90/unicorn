# Núcleo · Una sola interpretación por dato, lotes recuperables y módulos con una responsabilidad

Estado del cambio: **done** (2026-12-07): los diez pasos hechos y verificados. Archivo autorizado el 2026-12-07 («Sí, archivalo»). Sale de una revisión externa del núcleo Rust contrastada con el código el 2026-12-07 (los cinco hallazgos y la corrección de mensajes) más lo que agregó esa revisión: duplicidades del parseo de destinos, errores en español fuera de `NetError` y módulos que mezclan responsabilidades.

## Acuerdo

Pedido: «quiero mejorar el código, hacerlo más legible, fácil de explorar … evitemos duplicidades y reorganicemos arquitectura en las partes necesarias, no hace falta REESCRIBIR todo … No quiero sobre complejizar». Ante el plan propuesto: «sí me parece bien, procede a armar el spec con todas las mejoras». Explore queda confirmado con ese alcance (los ocho pasos de abajo).

Autorizaciones: armar el spec. **Implementación: autorizada para los ocho pasos** («aplica todo el spec», 2026-12-07); la medición del 08 se pide aparte si tarda más de ~1 minuto. Ampliación autorizada el 2026-12-07 («añadimos al spec y aplicas lo restante»): pasos 09 y 10, que antes se habían dejado como pendientes. Archivo: autorizado el 2026-12-07 («Sí, archivalo»).

## Objetivo

Cada dato se interpreta en un solo lugar, ningún fallo transitorio se toma como resultado definitivo y los módulos grandes se leen por responsabilidad. Se mantiene la arquitectura general: la CLI le pasa el trabajo a `unicorn-core`; la recuperación y el armado del contexto siguen separados; la reducción web se hace sobre `Document` y Blink sigue en el daemon.

**Continuidad:** `replace` la integración de eventos de las dos memorias (`memory/events.rs::integrate/take`, `memory/sessions/run.rs::integrate_events`), `read_targets`, las copias del parseo `ARCHIVO:A-B`/`ARCHIVO#nombre`, los mensajes de error en español visibles al agente. `extend` `index::update` (reintento de `Unreadable`) y `summarize` web (estado honesto). `preserve` la superficie de la CLI, el formato de salida, las claves de `unicorn.toml`, el esquema de las bases salvo la tabla nueva de lotes y el comportamiento de los pasos de reorganización (06, 07).
**Compatibilidad:** `breaking-approved` para el estado en `~/.unicorn`: los nombres de los lotes pendientes cambian y `memory.db`/`sessions.db` suman una tabla sin migración. Se prueba vaciando las dos memorias (`forget_all`, que usa `unicorn memory` con `--all`) o borrando `~/.unicorn/memory`, y arrancando de cero.

## Criterios

- Sin capas ni traits nuevos. La única abstracción compartida nueva es `memory/batch.rs` (mecánica de lotes); cada memoria sigue interpretando sus eventos.
- Los pasos de reorganización (06, 07) solo mueven código: diffs sin cambios de lógica, tests intactos salvo `use`.
- Cada paso borra lo que deja obsoleto (funciones, tests, comentarios) y trae su test de regresión. Tests con `UNICORN_HOME` aislado y sin red real.
- Docs vivas en el mismo paso cuando cambia un flujo o un archivo de estado (`memoria.md`, `estado.md`, `busqueda.md`, `fuentes.md`).

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| 01 | [Lotes de eventos recuperables y compartidos](01-lotes-de-eventos.md) | — | done |
| 02 | [Destinos de lectura con una sola interpretación](02-destinos-de-lectura.md) | — | done |
| 03 | [El índice reintenta archivos ilegibles](03-reintento-ilegibles.md) | — | done |
| 04 | [Respuesta web JSON con estado honesto](04-json-web-honesto.md) | — | done |
| 05 | [Errores visibles en inglés](05-errores-en-ingles.md) | — | done |
| 06 | [`config` dividido por responsabilidad](06-config-por-responsabilidad.md) | 05 | done |
| 07 | [Recursos del sistema fuera de la memoria de sesiones](07-recursos-del-sistema.md) | 01 | done |
| 08 | [Indexación por tandas, si la medición lo justifica](08-indexacion-por-tandas.md) | 03 | done |
| 09 | [Capas de `unicorn.toml` sin repetir cada campo](09-capas-sin-repetir.md) | 06 | done |
| 10 | [Apertura común de las dos bases de memoria](10-apertura-comun-de-memorias.md) | 01 | done |

Orden sugerido: 01 → 02 → 03 → 04 → 05 → 06 → 07 → 08. Los pasos 02, 03 y 04 son independientes entre sí. El 06 va después del 05 porque los dos tocan mensajes de `config.rs`; el 07 después del 01 porque los dos tocan `sessions/run.rs`. El 08 queda condicionado a la medición que describe.

## Aceptación de conjunto

1. Cortar el proceso entre el `commit` de la integración y el borrado del lote, y volver a integrar: cada evento cuenta una sola vez en las dos memorias. Un lote que no se pudo leer sigue en disco.
2. `head -n 10 informe.txt` con un archivo `10` en la carpeta registra como abierto solo `informe.txt`. `ARCHIVO:A-B` y `ARCHIVO#nombre` se interpretan con una sola función.
3. Un archivo guardado como `Unreadable` que vuelve a ser legible con el mismo tamaño y la misma fecha queda indexado como texto en la siguiente actualización.
4. `web URL "clave"` sobre un JSON cuyo valor supera el presupuesto entrega un extracto recortado o queda `Weak`, nunca texto vacío con estado `Ok`.
5. Ningún mensaje de error de `unicorn-core`/`unicorn-cli` que llegue al agente está en español.
6. `config.rs` y `sessions/run.rs` quedan divididos sin cambio de comportamiento: la suite pasa igual.

**Verificación (global).** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`. El Manager no cambia salvo que el paso 06 toque algo que el Manager consume (`unicorn admin`); en ese caso `go test ./...` en `installer/`. Sin benchmarks largos salvo el 08, y con autorización previa.

**Verificación hecha (2026-12-07).** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace` (585 tests) en verde; `go test ./...` en `installer/` en verde. `run::related::tests::a_definition_query_counts_its_callers` falló una vez con la suite completa y pasa solo y en `main`: es sensible a la carga (plazo de 400 ms). El trabajo del Manager en curso en otra sesión no se tocó, salvo el texto esperado en `installer/advanced_test.go`.

**Ajustes posteriores (2026-12-07).** `run/related.rs`: en los tests el plazo de búsqueda de llamadas es de 10 s (con 400 ms el test fallaba a veces con la suite en paralelo); cuatro corridas completas seguidas sin fallos. Verificado que dividir `config` solo movió código: la comparación de líneas contra `HEAD` difiere únicamente en mensajes, imports, encabezados y visibilidades. `rejects_http_errors_and_foreign_schemes` comprueba además el texto `HTTP 500`; no hay test de punta a punta con `unicorn web` porque la CLI bloquea a propósito las direcciones internas.
