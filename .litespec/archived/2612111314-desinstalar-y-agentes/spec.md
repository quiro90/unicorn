# Desinstalación selectiva, accesos directos elegibles e integraciones sin residuos

**Estado:** done. **Explore:** confirmado. Implementación de los cuatro pasos autorizada el 2026-12-11, con las tres decisiones abiertas aceptadas como se proponen. Archivo autorizado el 2026-12-11.

## Pedido y acuerdo

La persona pidió revisar tres flujos del Manager (`installer/`):

1. **Desinstalar** hoy borra todo sin opciones. Debe ofrecer, en el diálogo y antes de confirmar, casillas para **conservar** partes de los datos. Acordado:
   - Cinco casillas, **todas desmarcadas por defecto**: **Métricas**, **Claves API**, **Memoria**, **Modelos**, **Configuración**.
   - **Siempre** se quita (sin casilla): binarios de `<home>/bin` (unicorn y el Manager), entrada del PATH, tarea programada, accesos directos y la skill y los hooks de **todos** los agentes y perfiles; además, el estado interno (`installations.json`, `logs/`, `tmp/`, `after/`, `run/`).
   - Lo conservado queda en `~/.unicorn` **tal cual**, sin moverse ni tocarse.
   - Modelos agrupa Blink, Gemma y `llama-server` (quien quiera borrar solo uno lo hace a mano).
2. **Reinstalar o actualizar** sobre datos conservados: se toman automáticamente. Regla única, sin migraciones, exportación ni adaptadores: **si se lee y aplica a las opciones actuales, se queda; si no, se pisa** (se vuelve al predeterminado o se descarga de nuevo).
3. **Respaldos `.bak-unicorn`:** se eliminan por completo. No se generan ni se guardan.
4. **Activar y desactivar agentes o perfiles:** desactivar debe quitar de verdad la skill y los hooks, sin residuos.
5. **Instalación:** en el último paso del asistente se **pregunta** si crear el acceso directo del menú y el del Escritorio. El PATH sigue obligatorio (lo usan los hooks).

## Clasificación de `~/.unicorn` (ver `.litespec/docs/estado.md`)

| Casilla | Rutas |
|---|---|
| Métricas | `stats.json`, `stats.lock` |
| Claves API | entradas de Unicorn en el almacén seguro del sistema (no hay archivos) |
| Memoria | `memory/` salvo lo de Configuración y `memory/llama-server.log`: `relations.db*`, `events*.jsonl`, `explore.*`, `sessions.db*`, `sessions-events*.jsonl`, `sessions.lock` |
| Modelos | `models/` (Blink y `gemma-4-e4b`) y `llama/` |
| Configuración | `unicorn.toml` (incluye avanzados y `[sessions]`, con los flags de llama), `apis.toml`, `memory/sessions-setup.json`, `memory/calibrate/` |
| Siempre se borra | `bin/`, `installations.json`, `logs/`, `tmp/`, `after/`, `run/`, `memory/llama-server.log` y cualquier ruta no clasificada |

Decisiones de clasificación tomadas al especificar (revisables): `memory/calibrate/` va con Configuración porque es el resultado de calibrar `llama-server` y acompaña a `sessions-setup.json`. `memory/llama-server.log` es un registro y se borra siempre. Una ruta nueva en `<home>` que nadie clasifique se borra: conservar es explícito.

## Continuidad

- **replace** el flujo de desinstalación (`uninstall.go::uninstall`, `service.go::Uninstall`, `UninstallPreview`, el modal de `views/Settings.svelte`): de "todo" a "siempre + lo no marcado".
- **replace** `fsutil.go::rewriteWithBackup` por una reescritura sin respaldo. **Sin limpieza** de `.bak-unicorn` ya existentes: no hay instalaciones en producción; los del equipo de desarrollo se borran a mano.
- **extend** `install.go::pruneDeselected` (escaneo de todos los perfiles, como `detect`) y `hooks.go::removeHookEntries` (borra el archivo que queda vacío).
- **extend** el acceso directo (`install.go::installBase`, `shortcut.go::createShortcut`, `ApplyRequest`, `installations.json`) con la elección menú/Escritorio.
- **extend** `install.go::install` para validar los datos conservados con `resetIncompatible` (hoy solo lo usa `update`).
- **Compatibilidad: not-applicable.** No hay instalaciones en producción. `installations.json` suma un campo sin migración: si falta, se usa el valor por defecto.

## Evidencia relevada (para no redescubrir)

- `uninstall.go::uninstall` borra con `removeHome` → `os.RemoveAll(<home>)`; en Windows, si corre la copia de `bin/`, `selfremove_windows.go::removeAfterExit(<home>)` programa `rmdir` de **todo** `<home>` → con datos conservados debe recibir solo `bin/`.
- `uninstall.go::homeData` y `dataGroup` agrupan hoy en `sessions/relations/blink/gemma/llama/other`; la vista previa los muestra con tamaño.
- `install.go::pruneDeselected` solo recorre `readRegistry`; `readRegistry` descarta entradas cuyo archivo ya no "contiene unicorn" (`stillInstalled`) → un archivo fuera del registro nunca se limpia al desactivar. `uninstall.go::detect` sí escanea todos los perfiles (`env.allProfiles()`).
- `hooks.go::removeHooks` deja `{"hooks": {}}` cuando quita el único grupo (`hooks_test.go::TestRemoveHooksPositions`, caso "único").
- `fsutil.go::rewriteWithBackup` escribe `<archivo>.bak-unicorn` en cada cambio de un archivo existente (lo usan `installHooks` y `removeHookEntries`).
- `installBase` crea siempre menú y Escritorio; `Reapply` (`service.go`) e `update` (`install.go`) pasan por `installBase`.
- `unicorn_toml.go::resetIncompatible` ya valida `unicorn.toml` y `apis.toml` con `unicorn settings|apis --check <file> --compatible` y vacía el incompatible; solo lo llama `update`.
- `apis.go::readApis` necesita el CLI; antes de instalar la ventana no conoce modelo/URL de `apis.toml`, y `writeApis` borra cada sección de proveedor y la reescribe desde el plan → **perdería** modelo y URL conservados.
- `sessions.go::SessionsStatus` ya desactiva la memoria de sesiones si falta `llama-server` o el modelo; `disableSessions` quita la tarea.
- `diagnostics.go` informa el estado del acceso del menú y del Escritorio.

## Aceptación global

- Desinstalar sin marcar nada deja el equipo como antes de instalar: sin `<home>`, sin PATH, sin tarea, sin accesos, sin skills ni hooks de Unicorn en ningún perfil, sin claves y sin archivos de hooks vacíos.
- Desinstalar con casillas marcadas deja exactamente esas rutas (o claves) y nada más; reinstalar las usa sin pedir nada, salvo lo que no se pueda leer, que se pisa.
- Desactivar un agente o un perfil y aplicar no deja `unicorn/SKILL.md`, grupos de hooks de Unicorn, archivos de hooks vacíos ni `.bak-unicorn`.
- Nunca se escribe un `.bak-unicorn`.
- El asistente pregunta por los dos accesos directos; reaplicar y actualizar respetan la elección.

Verificación global (AGENTS.md, solo instalador): `cd installer/frontend && npm ci && npm run check && npm run build`; `cd installer && gofmt -l . && go vet ./... && go test ./...`. Pruebas con `UNICORN_HOME` y perfiles en carpetas temporales, `keyring.MockInit()` y sin red. Queda para la persona: el recorrido real en la ventana de Windows (desinstalar desde la copia instalada con autoborrado y reinstalar encima).

## Decisiones (aceptadas al autorizar)

1. Paso 02: las casillas de accesos directos vienen **marcadas** por defecto (propuesta).
2. Paso 02: cambiar la elección después de instalar queda **fuera de alcance**; se hace reinstalando.
3. Clasificación de `memory/calibrate/` (Configuración) y `memory/llama-server.log` (siempre se borra), ver arriba.

## Verificación (2026-12-11)

Agente: `gofmt -l .` vacío, `go vet ./...` y `go test ./...` en `installer/` OK; `npm run check` (0 errores, 0 avisos) y `npm run build` OK. En Rust, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace` tras el cambio de `stats/store.rs::load_from`. Pendiente de la persona: recorrido en la ventana real de Windows (asistente con un solo acceso, desinstalar desde la copia conservando datos, reinstalar encima y revisar Memorias, Estadísticas, Avanzado, API y Sesiones). El `stats.json` dañado ahora se pisa (paso 04).

Revisión de calidad posterior (sin cambio de comportamiento): `removeIntegration` une el borrado de skills, hooks y accesos de la desinstalación y la poda; `skillPath` es la única ruta de la skill; `stripHooks` lee una vez y escribe solo si cambió. Tras la revisión, Go (`gofmt`, `go vet`, `go test`) y frontend (`npm run check`, `npm run build`) OK.

## Cierre (2026-12-11)

Docs actualizadas: `.litespec/docs/instalador.md`, `estado.md`, `hook.md`, `cli.md` y `README.md`. Limitaciones: el recorrido real en la ventana de Windows queda para la persona, que itera si aparece algo. `cargo test --workspace` tiene un fallo ajeno a este cambio: `hook::tests::session_start_brings_the_guide` espera el texto anterior de `skills/unicorn/SKILL.md` (commit 2f9d9e1). Archivado con autorización explícita.

## Índice

| Paso | Prerrequisitos | Estado |
|---|---|---|
| [01. Integraciones sin residuos](01-integraciones-sin-residuos.md) | ninguno | done |
| [02. Accesos directos elegibles](02-accesos-directos.md) | ninguno | done |
| [03. Desinstalación selectiva](03-desinstalacion-selectiva.md) | 01, 02 | done |
| [04. Reinstalar sobre datos conservados](04-reinstalar-conservado.md) | 03 | done |
