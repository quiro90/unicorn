# 03 · Manager sin sesiones, web ni claves

Estado `done` · Requiere: 01, 02 · Covers: R4, R7 (Go), R8, R11, R14, R15, R16, R18 (instalador), R19

## Resultado

El Manager no tiene memoria de sesiones, Sesiones Cloud, llama-server, Gemma ni web, y no pide claves en ningún lado. Desinstalar trabaja sobre lo nuevo y ofrece borrar los restos viejos solo si se marca.

## Contexto

- **Backend que sale:** `sessions*.go`, `llama.go`, `llama_inventory.go`, `llama.json` (con sus tests), `hardware*.go`, `apis.go`, `keys.go`, `providers.go` (si es solo web) y la tarea programada de `schedule.go`. Ver cada archivo antes de borrarlo.
- **Backend que cambia:** `install.go` (pasos de claves, `writeApis`, `restoreSessions`), `plan.go`, `state.go`, `diagnostics.go` (modelos con `sessions`), `models.go` (queda solo Blink), `uninstall.go` y `registry.go` (grupos, claves, tarea, llama), `unicorn_toml.go` (`resetIncompatible` solo para `unicorn.toml`), `memory.go`, `main.go`, `go.mod` (sale `go-keyring`) y `contract_test.go`.
- **Frontend que sale:** `views/Api.svelte`, `Sessions.svelte`, `SessionsCloud.svelte`, `LlamaArgs.svelte`; `components/ProviderRows.svelte`, `WebSearchLogs.svelte`, `CloudProviderEditor.svelte`, `ModelChoice.svelte`, `SessionsTopic.svelte`, `SessionsDuplicates.svelte`; `lib/sessions.ts`, `lib/llama.ts`, `lib/duplicates.svelte.ts` y lo que quede sin uso en `app.svelte.ts` (`sessionsOn`, claves del asistente).
- **Frontend que cambia:** `navigation.ts` (sale `api`), `Wizard.svelte` (sale el paso «Búsquedas Web» y el texto «curl, búsqueda web»), `Home.svelte`, `Stats.svelte` (sección `web`), `Settings.svelte` (desinstalar), `Memory.svelte` (salen las pestañas Sesiones y Sesiones Cloud; el renombre es del paso 04), `Installed.svelte` (sale la pestaña Programas y Gemma; la página entera sale en el 04), `Advanced.svelte` (salen Web y las tarjetas de sesiones, Sesiones Cloud y llama-server; el orden nuevo es del 04) y `labels.ts`.
- **Restos (R15):** ver «Decisiones y supuestos» en spec.md. Para detectar y borrar la tarea vieja se conserva lo mínimo de `schedule.go` (`installed`, `remove`); si no hay restos, la casilla no aparece.
- **Al instalar o actualizar** no se borra ni se migra nada viejo (R15). Un `unicorn.toml` que el CLI no acepta se restablece con `resetIncompatible` (R16).

## Tareas

- [x] Backend: borrar lo de sesiones, llama, Gemma, hardware, web y claves; quitar `go-keyring` de `go.mod` y `go.sum`.
- [x] Instalación: el plan y `install.go` sin pasos de claves, sesiones ni llama; `resetIncompatible` solo para `unicorn.toml`.
- [x] Desinstalación: grupos nuevos. `config` = `unicorn.toml`; `models` = Blink; `memory` = relación de archivos. Salen las claves, la tarea y llama-server de la vista previa y del borrado.
- [x] Restos viejos (R15): `UninstallPreview` informa los que detecta. El diálogo muestra la casilla aparte «Restos de versiones anteriores», **desmarcada**, con la lista; se borran solo si se marca. Las claves viejas no se tocan, y el texto dice que se borran desde el administrador de credenciales del sistema.
- [x] Frontend: borrar las vistas, componentes y libs de la lista; sacar la página `api` de `navigation.ts`, el paso del asistente, las tarjetas de Resumen, la sección web de Estadísticas, las pestañas Sesiones y Sesiones Cloud de Memorias, Programas y Gemma de Instalados, y Web y sesiones de Avanzado. Sacar de `labels.ts` las claves `web.*`, `recall.*` y `sessions_cloud.*`.
- [x] Regenerar los bindings de Wails si cambia la API de `ManagerService`.
- [x] Docs: `instalador.md` sin Búsquedas Web, claves, sesiones, llama ni hardware; desinstalación con los grupos nuevos y la casilla de restos.
- [x] Tests Go: borrar los de lo eliminado; tests nuevos para la detección de restos y para que desinstalar los borre solo con la casilla marcada (con `UNICORN_HOME` aislado).
- [x] `npm --prefix installer/frontend ci`, `run check` y `run build`; `gofmt -l installer/backend`, `go vet` y `go test`.

## Aceptación

- Con un home de prueba que tiene `memory/sessions.db`, `apis.toml`, `llama/` y `tmp/sources.db`, instalar no los toca. La vista previa de desinstalar los lista; con la casilla desmarcada quedan y con la casilla marcada se borran (test Go).
- Sin restos, la casilla no aparece.
- Ninguna pantalla pide claves ni menciona sesiones, llama-server, Gemma o búsqueda web (revisar con `rg` en `installer/frontend/src`).
- Verificación de frontend y Go sin errores.

## Para continuar

Hecho el 20/12/2026.

- Backend: salen `sessions*.go`, `llama*.go`, `llama.json`, `hardware*.go`, `apis.go`, `keys.go`, `providers.go`, `archive.go` y `contract_test.go`; `go mod tidy` quita `go-keyring` y `wincred`. `schedule.go` queda solo para detectar y quitar la tarea vieja, y `main.go` termina sin ventana si la tarea vieja lo lanza con `--sessions`.
- Restos (R15): `legacy.go` (`isLegacy`, `hasLegacyFiles`), grupo `legacy` en `dataGroup`, `UninstallKeep.CleanLegacy` y `UninstallPreview.LegacyTask`. Tests: `TestReinstallLeavesLegacyFiles`, `TestLegacySchedulerDetectsAndRemoves`, `TestUninstallRemovesTheLegacyTaskOnlyWhenAsked` y los casos de `uninstall_test.go` (sin restos no hay grupo ni casilla; desmarcada quedan; marcada se borran).
- `resetIncompatible` valida solo `unicorn.toml`.
- Frontend: salen las vistas Api, Sessions, SessionsCloud, LlamaArgs e Installed, y sus componentes y libs. El asistente queda en Bienvenida → Agentes → Confirmar → Instalación. Bindings regenerados.
- En `installer/frontend/src` no quedan pantallas de sesiones, llama-server, Gemma, claves ni búsqueda web; solo el texto de la casilla de restos en Configuración.
- `npm ci`, `run check` (0 errores, 0 avisos), `run build` y `npm test` pasan; `gofmt -l` queda vacío, y `go vet` y `go test ./...` pasan.

Docs: `instalador.md`, `estado.md`.
