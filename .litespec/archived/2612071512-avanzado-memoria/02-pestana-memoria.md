# 02 · Pestaña Memoria en Avanzado

Requiere: 01 (`BOUNDS` ya reordenado y con el test de grupos seguidos).

## Resultado

Avanzado tiene tres pestañas: Búsqueda y lectura, Web y **Memoria**. La pestaña «llama-server» deja de existir como tal. Memoria tiene tres secciones separadas, cada una con su título y una línea que dice a qué memoria afecta:

| Sección | Opciones | Dónde se guarda |
|---|---|---|
| **Memoria de archivos** (qué archivos se usan juntos; siempre activa) | Archivos «often used with» (`output.often_used_max`), Tope de espacio (`memory.relations_mb`, nueva en el catálogo) | `unicorn.toml` vía `SetAdvanced` |
| **Memoria de sesiones** (notas de tus conversaciones; opcional) | Cada cuánto procesa, Tope de espacio, Temas de recall (`recall.topics`), Tope de recall (`recall.tokens`) | intervalo: `SessionsSetInterval`; tope: `SessionsSetBudget`; recall: `SetAdvanced` |
| **llama-server** (el motor de la memoria de sesiones) | Lo de hoy (`LlamaArgs.svelte`) | como hoy |

## Decisiones locales

- `memory.relations_mb` entra a `BOUNDS` (tab `memory`, grupo `files`, unidad nueva `mb`) con el rango de `RELATIONS_MB` de `config.rs`. Se borran `memoryMinMB`/`memoryMaxMB`, `writeMemoryBudget` y `SetMemoryBudget` en Go si nadie más los usa (hoy solo `Memory.svelte`); si el asistente los usa, quedan.
- El intervalo y el tope de sesiones **no** pasan a `BOUNDS`: el intervalo reprograma la tarea programada y escribir `[sessions]` desde el catálogo podría cambiar el estado de la memoria de sesiones. Se muestran como filas propias de la sección, con los mismos valores fijos de hoy (`INTERVALS`, `BUDGETS`), y entran al mismo borrador: «Guardar» llama primero a `SetAdvanced` y después a los dos setters de Go, solo si cambiaron. Si falla uno, se avisa cuál y el resto queda guardado.
- `recall.*` pasa al tab `memory`, grupo `recall` (ya existe); `output.often_used_max` pasa al tab `memory`, grupo `files`.
- Con la memoria de sesiones apagada, sus secciones (Memoria de sesiones y llama-server) se ven atenuadas, no se editan y muestran el aviso de hoy («Activá la memoria de sesiones en Memorias › Sesiones…»). La memoria de archivos siempre se edita.
- «Restablecer» de la pestaña vuelve a los valores por defecto de lo de `unicorn.toml`, y del intervalo y el tope de sesiones (los de `SessionsEnable`). Supuesto: esos valores están en Go; si no, se toman de ahí y se anotan acá.
- `Advanced.svelte` acepta la pestaña inicial (para el enlace del paso 03), con el mismo patrón que `app.go('installed', 'programs')`.

## Textos (es)

| Opción | Título | Descripción |
|---|---|---|
| `output.often_used_max` | Archivos sugeridos | Cuántos archivos relacionados se sugieren después de una búsqueda («often used with»). 0 lo apaga. |
| `memory.relations_mb` | Tope de espacio | Cuánto puede ocupar en disco. Al llenarse se olvidan primero las relaciones menos usadas. |
| intervalo | Cada cuánto procesa | Cada cuántos minutos se procesan las conversaciones que quedaron quietas. |
| tope de sesiones | Tope de espacio | Cuánto pueden ocupar las notas. Al pasar el 90 % se olvida primero lo reemplazado y lo menos usado. |
| `recall.topics` | Temas por consulta | Cuántos temas devuelve `unicorn recall`. |
| `recall.tokens` | Tope de una consulta | Tokens de la respuesta de `unicorn recall`, repartidos entre los temas. |

## Tareas

- [x] `BOUNDS`: tabs y grupos de `often_used_max` y `recall.*`; `memory.relations_mb` nueva con su unidad; test de rango.
- [x] Go: borrar la validación duplicada del tope de archivos si queda sin uso; bindings regenerados.
- [x] `Advanced.svelte`: pestaña Memoria, tres secciones, filas de intervalo y tope de sesiones en el borrador, guardado en orden, pestaña inicial.
- [x] `LlamaArgs.svelte` dentro de la sección llama-server, sin cambiar su lógica.
- [x] Test de Go: no hizo falta (el servicio no tiene lógica nueva; `SetAdvanced` ya es genérico por `sección.clave`).

## Implementación

- Diferencias con lo propuesto:
  - **«Restablecer» no toca el intervalo ni el tope de sesiones:** sus valores por defecto viven en Go y Rust, y exponerlos pedía una API nueva. Las dos filas son selectores sin botón de restablecer, y el diálogo de «Restablecer todo» lo aclara.
  - `memory.relations_mb` ahora la valida el recorrido de `BOUNDS` (rango tomado de `RELATIONS_MB`); se borró la comprobación aparte en `Config::validate`, con el mismo mensaje.
  - Con sesiones apagadas, la sección llama-server muestra solo su título y una línea (no se monta `LlamaArgs`). La pestaña Memoria ya no se deshabilita, y el aviso lleva a Memorias › Sesiones.
- Borrado en Go: `memoryMinMB`/`memoryMaxMB`, `writeMemoryBudget`, `SetMemoryBudget` y sus tests (`TestMemoryBudgetIsWrittenInRangeAndKeepsTheRest` y el caso de idioma en `TestErrorsFollowTheLanguage`). Bindings regenerados con `wails3 generate bindings`.
- Verificación: `cargo test -p unicorn-core config`; `gofmt -l .` (vacío), `go vet ./...`, `go test ./...` (ok); `npm run check` (0 errores), `npm run build` (ok). Falta la verificación en la ventana real (la corre el usuario).

Docs: instalador.md — Avanzado › Memoria tiene tres secciones; el intervalo y el tope de sesiones entran al borrador y los guardan `SessionsSetInterval`/`SessionsSetBudget`; `memory.relations_mb` es una clave del catálogo y su rango sale de `RELATIONS_MB`.

## Aceptación

- `cargo test --workspace`, `npm run check`, `go vet ./...` y `go test ./...` pasan.
- En el Manager (lo verifica el usuario): cambiar «Cada cuánto procesa» y Guardar reprograma la tarea (se ve en Memorias › Sesiones); cambiar el tope de archivos queda en `unicorn.toml` como `[memory] relations_mb`; con sesiones apagadas, esas dos secciones no se editan.
