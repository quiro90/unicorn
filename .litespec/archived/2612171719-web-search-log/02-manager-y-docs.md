# 02 · Manager (tabla, Avanzado y renombre a Búsquedas Web) y docs

**Cubre:** R4, R6, R7, R8, R9 · **Requiere:** 01

## Resultado

Unicorn Manager renombra «Servicios API» a **Búsquedas Web** (es) / **Web search** (en), expone **Registros de búsquedas** en **Avanzado › Web** (recortando la tabla al guardar si el tope baja o se pone en `0`), muestra la tabla de últimos registros debajo de los proveedores con **Recargar** y **Vaciar**, y actualiza la documentación viva.

## Contrato consumido del paso 01

- `unicorn settings` entrega `web.log_limit` (`tab: "web"`, `group: "web"`, `unit: "entries"`, `kind: "int"`, `min: 0`, `max: 500`, `step: 1`, `default: 50`).
- `unicorn apis --log` devuelve JSON:
  ```json
  {"limit": 50, "entries": [{"id": 1, "at": 1765980000, "agent": "claude", "query": "...", "url": "", "provider": "gemini", "error": "", "ms": 420, "chars": 1200}]}
  ```
- `unicorn apis --log-clear` vacía `web_log`.
- `unicorn apis --log-trim` recorta `web_log` al `web.log_limit` actual de `~/.unicorn/unicorn.toml`.

## Puntos tocados y diseño local

- **Backend Go (`installer/backend/`):**
  - `installer/backend/apis.go` (o nuevo `web_log.go` si queda más claro):
    - Tipos `WebSearchLog` (`Limit int`, `Entries []WebSearchLogEntry`) y `WebSearchLogEntry` (`ID int64`, `At int64`, `Agent`, `Query`, `URL`, `Provider`, `Error`, `MS int64`, `Chars int64`).
    - Métodos en `ManagerService` (sin pasar por `s.run`, igual que `Stats` y `AdvancedSettings`):
      - `WebSearchLogs() (WebSearchLog, error)` → `cliJSON(s.env, &out, "apis", "--log")`.
      - `ClearWebSearchLogs() error` → `s.env.cli.run(s.env.home, "apis", "--log-clear")`.
  - `installer/backend/advanced.go`:
    - Tras `writeChecked` exitoso en `SetAdvanced` (si `values` incluye `"web.log_limit"`) y en `ResetAdvanced` (si `keys` está vacío o incluye `"web.log_limit"`), llamar `s.env.cli.run(s.env.home, "apis", "--log-trim")` para aplicar de inmediato el recorte o borrado (si falla el recorte, devolver o propagar el error claro).
  - `installer/backend/uninstall.go` y `installer/backend/apis.go`:
    - Renombrar «claves de Servicios API» / «API Services keys» en `keptNames` (`uninstall.go`) a «claves de Búsquedas Web» / «Web search keys», y el aviso de `writeApis` en `apis.go` («Restablecelo en Búsquedas Web» / «Reset it in Web search»).
  - Actualizar tests de Go (`advanced_test.go`, `uninstall_test.go`, y nuevos tests para `WebSearchLogs`, `ClearWebSearchLogs` y el disparo de `--log-trim`).
  - Regenerar bindings TS de Wails (`installer/frontend/bindings/github.com/quiro90/unicorn/installer/`) — verificar si `wails3 generate bindings` está instalado o actualizar los bindings generados de forma consistente con Wails v3.
- **Frontend Svelte (`installer/frontend/src/`):**
  - **Renombre «Servicios API» → «Búsquedas Web»** (es) / **«Web search»** (en):
    - `lib/navigation.ts`: etiqueta de `api` (y evaluar si el ícono `globe` o `key` queda mejor; mantener `globe` o `key` — dejamos `globe` si no choca con otra sección, o mantenemos `key` para no cambiar íconos sin pedido; mantendremos `globe`? No: conservar `key` salvo pedido, o `globe` ya que ahora engloba búsqueda web y proveedores — mejor conservar `globe` o `key` como supuesto menor y explicitarlo).
    - `views/Api.svelte`: título `Búsquedas Web` / `Web search`.
    - `components/ApplyBar.svelte`: `otherName`.
    - `components/UnsavedDialog.svelte`: lista de `sections`.
    - `views/Home.svelte`: métrica de la tarjeta (antes «Servicios API»).
    - `views/Wizard.svelte`: paso 3 («Búsquedas Web» / «Web search»).
    - `views/Settings.svelte`: casilla de desinstalación («Claves de Búsquedas Web» / «Web search keys»).
  - **Avanzado › Web:**
    - `lib/advanced/labels.ts`: agregar `'web.log_limit'` (`Registros de búsquedas` / `Search logs`, descripción clara de que `0` los apaga y borra los guardados) y unidad `entries: ['registros', 'entries']`.
  - **Tabla de últimos registros en `views/Api.svelte`:**
    - Componente `components/WebSearchLogs.svelte` montado debajo de `<ProviderRows />` en `views/Api.svelte` (solo en el administrador; `Wizard.svelte` sigue mostrando solo `<ProviderRows />`).
    - Cabecera con título (`Últimas búsquedas` / `Recent searches`), contador (`N / límite`), botón **Recargar** y botón **Vaciar** (deshabilitado si no hay filas; abre `ConfirmDialog` antes de llamar `ClearWebSearchLogs`).
    - Si `limit === 0`: aviso compacto indicando que el registro está desactivado con enlace «Ajustar en Avanzado» (`app.go('advanced', 'web')`).
    - Tabla con clases existentes (`glass card`, `table`, `mono`, `num`, con scroll horizontal si hace falta para URLs/consultas largas y `title` con texto completo al pasar el mouse):
      - Columnas: **Fecha** (`fmt.date` o fecha+hora local corta), **Asistente**, **Consulta**, **Dirección**, **Proveedor**, **Estado** (OK / motivo de fallo resaltado), **Tiempo** (`fmt.ms`), **Texto** (`fmt.num` chars).
- **Documentación viva:**
  - `.litespec/docs/fuentes.md`: documentar `web_log` en `tmp/sources.db`, `[web] log_limit`, 1 fila por proveedor y las flags de `unicorn apis`.
  - `.litespec/docs/instalador.md`: actualizar el nombre de la sección a **Búsquedas Web**, los métodos nuevos de `ManagerService`, la tabla debajo de los proveedores y la clave en Avanzado › Web.
  - `.litespec/docs/estado.md`: actualizar la fila de `tmp/sources.db` para incluir `web_log`.

## Tareas

- [x] Implementar `WebSearchLogs`, `ClearWebSearchLogs` y el recorte automático `--log-trim` en `SetAdvanced`/`ResetAdvanced` en `installer/backend/`, con tests unitarios en Go.
- [x] Actualizar textos de desinstalación y avisos en `installer/backend/uninstall.go` y `apis.go` (y sus tests).
- [x] Regenerar/actualizar bindings TS de Wails para `WebSearchLogs` y `ClearWebSearchLogs`.
- [x] Renombrar «Servicios API» → «Búsquedas Web» / «Web search» en las vistas y componentes de `installer/frontend/src/`.
- [x] Agregar `'web.log_limit'` y la unidad `entries` en `installer/frontend/src/lib/advanced/labels.ts`.
- [x] Crear `installer/frontend/src/components/WebSearchLogs.svelte` e integrarlo debajo de `<ProviderRows />` en `views/Api.svelte`.
- [x] Actualizar `.litespec/docs/fuentes.md`, `.litespec/docs/instalador.md` y `.litespec/docs/estado.md`.
- [x] Correr `npm --prefix installer/frontend run check`, `npm --prefix installer/frontend run build`, `gofmt -l installer/backend`, `go -C installer/backend vet ./...` y `go -C installer/backend test ./...`.

## Aceptación

- Tests de Go en verde cubriendo `WebSearchLogs`, `ClearWebSearchLogs`, el llamado a `apis --log-trim` al guardar/restablecer `web.log_limit`, y los textos actualizados de desinstalación.
- `npm --prefix installer/frontend run check` y `npm --prefix installer/frontend run build` pasan sin errores ni warnings de tipos.
- No queda ninguna etiqueta visible «Servicios API» ni «API services» en `installer/frontend/src/` ni en mensajes de `installer/backend/`.
- En `views/Api.svelte`, debajo de `<ProviderRows />`, se muestran las columnas pedidas, el aviso con enlace a *Avanzado › Web* cuando `limit === 0`, y las acciones **Recargar** y **Vaciar** con confirmación.
- Verificación manual final (usuario): abrir Unicorn Manager compilado, hacer búsquedas web y una lectura de URL, ver las filas por proveedor, bajar el límite en *Avanzado › Web* y confirmar recorte/vaciado.

## Resultado verificado

- `wails3 generate bindings -ts -i -dir installer/backend -d installer/frontend/bindings`: OK (65 métodos, 55 modelos).
- `npm --prefix installer/frontend run check`: OK (0 errors, 0 warnings).
- `npm --prefix installer/frontend test`: OK (35/35 tests en verde).
- `npm --prefix installer/frontend run build`: OK.
- `gofmt -l installer/backend`: sin diferencias.
- `go -C installer/backend vet ./...`: OK.
- `go -C installer/backend test ./...`: OK (`github.com/quiro90/unicorn/installer`).
- Pendiente de verificación visual en ventana real por el usuario.
- Docs: `instalador.md` actualizado con el renombre a **Búsquedas Web**, los métodos `WebSearchLogs`/`ClearWebSearchLogs`, el componente `WebSearchLogs.svelte` y el recorte al cambiar `web.log_limit`.
