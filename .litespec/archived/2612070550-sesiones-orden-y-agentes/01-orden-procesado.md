# 01 · Orden de procesado: recientes con cupo, atrasados con reserva

## Resultado

Cada corrida de `unicorn memory sessions` reparte sus `max_blocks` (20 por defecto) entre dos grupos:

- **Recientes:** historiales con `Ready::modified` dentro de las últimas 48 h (`now - modified < RECENT`), del más nuevo al más viejo. Usan hasta `max_blocks - reserva`.
- **Atrasados:** el resto, del **más viejo** al más nuevo. Tienen reservados `reserva = max(max_blocks / 4, 1)` bloques (5 de 20).
- Lo que un grupo no usa pasa al otro: primero recientes hasta su tope, después atrasados hasta completar, y si sobra, se siguen los recientes.
- El tope de `max_minutes` corta igual que hoy; como los recientes van primero, el corte cae sobre lo que sigue.

## Código

- `crates/unicorn-core/src/memory/sessions/run.rs`:
  - `run`: reemplazar `ready.sort_by_key(|r| Reverse(r.modified))` por el plan nuevo.
  - **nuevo** `const RECENT: u64 = 48 * 60 * 60` (con comentario del porqué: retomar sesiones de hoy y ayer).
  - **nuevo** `fn plan(ready: &[Ready], now: u64, max_blocks: usize) -> Vec<(usize, usize)>`: función pura que devuelve, en orden, `(índice del historial, cantidad de bloques a tomar desde donde quedó)`. Un historial puede aparecer dos veces (una tanda en la fase de recientes y el resto si sobra cupo al final); dentro de un historial los bloques van siempre en orden (el offset avanza en orden).
  - `process`: recorrer el plan en vez de `ready` entero. Mantener la regla actual de que si un bloque de un historial falla, el resto de ese historial espera a la próxima corrida (aunque aparezca de nuevo en el plan), y `MAX_FAILED_IN_A_ROW`.
  - `summary.pending` sigue siendo `total - blocks - failed`.

## Tareas

- [x] `RECENT` y `plan` en `run.rs`, con el flujo principal arriba y la función pura abajo.
- [x] `process` consume el plan respetando el orden por historial y el corte por fallo.
- [x] Tests unitarios de `plan` (en `run.rs`, módulo `tests`):
  - 30 bloques recientes y 30 atrasados → 15 recientes (del más nuevo) y 5 atrasados (del más viejo).
  - Solo recientes (40) → 20 recientes. Solo atrasados (40) → 20 atrasados, del más viejo.
  - 3 recientes y 40 atrasados → 3 recientes y 17 atrasados.
  - 30 recientes y 2 atrasados → 2 atrasados y 18 recientes.
  - `max_blocks = 1` → reserva 1: el bloque va al atrasado si hay, si no al reciente.
- [x] Test de corrida (como los existentes con `Deps` falsos): un historial reciente y uno viejo con bloques listos; el viejo recibe bloques en la primera corrida aunque el reciente tenga más que el tope.

## Aceptación

- `cargo test -p unicorn-core sessions::run` pasa con los casos anteriores.
- Con un solo grupo presente, el comportamiento por corrida es el de hoy (todos los bloques al grupo presente).

Docs: pendiente (paso 07: `memoria.md`, orden de procesado y por qué).

## Resultado (2026-12-07)

- Hecho: `RECENT`, `plan` y `take` en `run.rs`; `process` recorre el plan con cursor por historial y `stalled` tras un fallo.
- `cargo test -p unicorn-core --lib sessions::run`: 12 ok (4 nuevos: reparto 15/5, grupos solos o cortos, cupo 1, corrida con historial viejo de hace 10 días que recibe el bloque reservado).

