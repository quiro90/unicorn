# Revisión de calidad: correcciones de sesiones-editar, post-tool-umbral y bench-sandbox

Estado del cambio: **done** (2026-12-09).

## Pedido y acuerdo (2026-12-09)

Una revisión estática de HEAD (49ff78e) de los specs archivados `2612091432-sesiones-editar`, `2612091432-post-tool-umbral`, `2612091432-bench-sandbox-caso` y `2612091432-bench-g1-headless` confirmó que están implementados. También encontró errores de comportamiento, duplicación y deuda de estructura. Pedido del usuario: «si mejoremos todo, prioridad alta y prioridad baja crea otro litespec». Este spec incluye todos los hallazgos confirmados (prioridad alta, media y baja). Los dudosos o informativos que no se toman quedan en «Fuera de alcance».

Autorizaciones: implementación autorizada el 2026-12-09 («aplica el spec»), pasos 01–03. Archivo autorizado el 2026-12-09 («archiva el spec»).

## Alcance

- **Sesiones** (`memory/sessions/edit.rs`, `unicorn-cli/src/memory.rs`, `installer/sessions.go`, `installer/frontend/src/lib/pending.svelte.ts`, `lib/app.svelte.ts`, `components/SessionsTopic.svelte`, `components/InlineEdit.svelte`, `views/Sessions.svelte`).
- **Post-tool** (`crates/unicorn-core/src/run/after.rs` → `run/after/`, `run/found.rs`, `config/mod.rs`, `views/Advanced.svelte`).
- **Bench** (`bench/general/`: `run.py`, `profiles.py`, `clients.py`, `clean.py`, `client_events.py`, `godot.py`, `test_general.py`).
- **Fuera de alcance:** el trabajo de `2612092100-dev-log` y sus archivos (`devlog/`, `Modal.svelte`, `filter.ts`, `Stats.svelte`, `ProjectPicker.svelte`). Tampoco: medir la latencia del post-tool con un benchmark, calcular Blink fuera de la transacción de `edit_note`, que el popup conserve una edición abierta al cerrarse, validar el `f32` crudo en `fits_step`, que las estadísticas del hook se anoten cuando no se reemplaza la salida (anterior a estos cambios), y la corrida de 8 casos del bench.

## Decisiones compartidas

- Cada corrección va con su test cuando cambia un comportamiento; las de limpieza pura se cubren con los tests que ya hay.
- **Continuidad:** `preserve` para el comportamiento acordado en los specs archivados (reglas de edición, guardado diferido de 5 s con Deshacer, tramos del post-tool, aislamiento del bench). `replace` donde se corrige: `Pending.flush` (devuelve si guardó y espera un guardado en curso), el título por `--title=` y el respaldo sin Blink. `after.rs` pasa a ser la carpeta `run/after/` sin cambiar la interfaz pública (`reduce`, `reduce_with`). Compatibilidad: `not-applicable` (sin usuarios; los consumidores cambian juntos).
- Se borran en el mismo cambio la reexportación de `errorText` en `app.svelte.ts`, los derives sin uso y los comentarios desactualizados.

## Aceptación general

- Requeridos: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `npm run check && npm run build`, `gofmt -l .`, `go vet ./...` y `go test ./...` sin errores ni avisos. Para el bench: `python -m unittest discover -s bench/general` (corre ~4 min: preguntar antes).
- Si `dev-log` tiene la compilación rota en el checkout, se anota y se verifica lo propio con los tests de cada paquete.
- Prueba en la app (la hace el usuario): cerrar la app durante los 5 s con el CLI fallando y comprobar que no se cierra y que avisa; editar un título que empieza con `-`.
- **Verificado** (2026-12-09, con los cambios de `dev-log` en el mismo checkout): `cargo fmt --all --check` ok; `cargo clippy --workspace --all-targets -- -D warnings` limpio; `cargo test --workspace` 640 ok (núcleo 570); `gofmt -l .` vacío, `go vet ./...` y `go test ./...` ok; `npm run check` 0/0 y `npm run build` ok. La suite completa del bench queda fuera por decisión del usuario; la prueba en la app la hace el usuario.
- `cargo fmt --all` se corrió una vez en el paso 01 y formatea todo el workspace, también los archivos de `dev-log` en curso (solo formato).

## Pasos

| Paso | Requiere | Estado |
|---|---|---|
| [01 Sesiones: cierre seguro, título con guion y respaldo sin Blink](01-sesiones.md) | — | done |
| [02 Post-tool: `after/` en módulos, recorrido de `Found` y bordes](02-post-tool.md) | — | done |
| [03 Bench: aislamiento nativo, portabilidad y duplicación](03-bench.md) | — | done |

Los tres pasos son independientes y no comparten archivos.

## Cierre (2026-12-09)

- Los tres pasos hechos. Verificación global en verde: Rust (fmt, clippy, 640 tests), Go y frontend (check y build).
- Exclusión acordada con el usuario («los bench no corras, solo los test»): `python -m unittest discover -s bench/general` completo no se corrió. Del bench se verificaron los 12 tests de `test_general` tocados y `test_clean`.
- Limitación: la prueba en la app (cierre con guardado fallido, título con `-`) la hace el usuario y no fue reportada antes de archivar.
- Docs: `memoria.md` (Correcciones), `instalador.md` (Memoria de sesiones), `hook.md` (post-tool) y `bench/general/README.md`.
