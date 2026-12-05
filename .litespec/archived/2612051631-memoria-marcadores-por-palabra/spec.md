# Memoria de sesiones · marcadores por palabra

Estado del cambio: **done** (2026-12-05). Cambio chico de un solo paso, inline.

## Objetivo

Los marcadores que deciden el **piso de interés** de un tema (`topics::has_floor`, `KEEP_MARKERS`) y la **línea de inicio** (`recall::start_line`, `OPEN_MARKERS`) dejan de compararse como subcadenas y pasan a compararse por **palabra**. Así se evitan falsos positivos como `queda` dentro de "búsqueda" o `todo` dentro de "todos" o "método". Esos falsos positivos protegen casi todos los temas cuando se limpia la base y hacen que la línea de inicio avise de temas sin nada pendiente.

Fuera de alcance: cerrar pendientes con un umbral de reemplazo más bajo. Primero hay que medirlo con `sessions-eval`.

## Acuerdo

- 2026-12-05: el usuario preguntó si la lógica de borrado podía perder algo de interés. Se le propuso comparar los marcadores por palabra y aceptó («Sí, arreglalo»). Pidió pasar primero por un spec («con litespec hagamos un spec primero»).
- **Implementación:** autorizada para este alcance, una vez que el usuario revise el spec.
- **Archivo:** autorizado («Sí, archivalo», 2026-12-05).

## Continuidad

`replace`: la regla de coincidencia de `topics::mentions` y las listas `KEEP_MARKERS` y `OPEN_MARKERS`. `preserve`: las firmas de `has_floor`, `start_line` y `cleanup`, y el formato de `sessions.db`. Compatibilidad: `not-applicable`, porque los marcadores se evalúan al leer y no se guarda nada derivado de ellos.

Relación: toca código del cambio [2612041421-unicorn-memoria-sesiones](../../specs/2612041421-unicorn-memoria-sesiones/spec.md), que sigue abierto (paso 07, uso real). No cambia nada de lo que ese cambio verificó.

## Paso único: marcadores por palabra

**Resultado:** una línea vigente cuenta como decisión o pendiente solo si alguna de sus **palabras** (texto con `tokenize::fold`, separado en lo que no es alfanumérico) **empieza** con un marcador.

**Decisiones:**
- **Prefijos de palabra**, no palabras enteras. Así entran las conjugaciones y los plurales: `decid` (decidió, decidimos, decided), `pendient` (pendiente, pendientes), `falt` (falta, faltan, faltó).
- **Se quitan `queda` y `todo`.** `queda` es redundante, porque "queda pendiente" ya entra por `pendient`; además, como prefijo coincide con "quedó resuelto". `todo` en español es "todo"; el `TODO` en inglés ya lo cubre `pending`.
- **Listas propuestas:**
  - `KEEP_MARKERS`: `decid`, `eligi`, `elegi`, `acord`, `chose`, `agreed`, `pendient`, `pending`, `falt`.
  - `OPEN_MARKERS`: `pendient`, `pending`, `falt`.
- Supuesto: los modelos escriben el estado con estas palabras, porque el prompt pide "decided, proposed, done, discarded or left pending" ([extract.rs:18](../../../crates/unicorn-core/src/memory/sessions/extract.rs)). Si `sessions-eval` muestra otras formas, se agregan después.

**Tareas:**
- [x] `topics::mentions` ([topics.rs:223](../../../crates/unicorn-core/src/memory/sessions/topics.rs)): comparar por prefijo de palabra. Actualizar `KEEP_MARKERS` y `OPEN_MARKERS` y sus comentarios.
- [x] Test nuevo en `topics.rs`: `mentions` da `true` con "Se decidió `SQLite`.", "Quedan pendientes los tests" y "Falta medir"; da `false` con "Mejorar la búsqueda", "Todos los métodos" y "quedó resuelto".
- [x] El test `the_start_line_names_topics_with_open_items_only` ([recall.rs:352](../../../crates/unicorn-core/src/memory/sessions/recall.rs)) sigue pasando. Agregar en su fixture un tema sin pendientes que contenga "búsqueda", y comprobar que no aparece en la línea.
- [x] [memoria.md](../../docs/memoria.md): la línea de inicio avisa solo de **pendientes**, no de decididos (línea 68). El piso se da por palabras de decisión o de pendiente, comparadas por prefijo de palabra (línea 63).

**Aceptación:**
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace` pasan.
- Los tests de arriba cubren los falsos positivos y los casos verdaderos.

**Estado del paso:** done (2026-12-05).

**Comprobación** (sobre `cc5aa4b` con los cambios sin commit): `cargo fmt --all --check` y `cargo clippy --workspace --all-targets -- -D warnings` sin avisos; `cargo test --workspace`: 393 + 21 + 17 + 8 pasan, 0 fallan. Tests nuevos: `topics::tests::markers_match_the_start_of_a_word_not_any_substring`; `recall::tests::the_start_line_names_topics_with_open_items_only` ahora agrega un tema «Búsqueda» con «todos los métodos» y comprueba que no sale en la línea.

Docs: memoria — el piso y la línea de inicio comparan marcas por comienzo de palabra (`topics::mentions`, `KEEP_MARKERS`, `OPEN_MARKERS`); la línea de inicio avisa solo de pendientes, de los 50 temas más recientes y con hasta 3 títulos. Ya está en [memoria.md](../../docs/memoria.md).

## Cierre

Verificado: el único paso está hecho, con fmt, clippy y `cargo test --workspace` en verde. Docs: [memoria.md](../../docs/memoria.md) ya estaba actualizado en el mismo cambio; el índice no cambia porque la nota y su propósito siguen iguales. Pendiente fuera de alcance: cerrar pendientes con un umbral de reemplazo más bajo, después de medirlo con `sessions-eval`.
