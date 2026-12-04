# 02 · Servicio Go para la GUI

Estado: done · Requiere: 01

## Resultado

Un servicio Wails (`ManagerService`, nuevo, `service.go`) expone al frontend, con bindings TS generados y versionados, todo lo que la GUI necesita: leer el estado real, aplicar un plan con progreso en vivo, desinstalar, revisar modelos, reaplicar, estadísticas, diagnóstico y acceso directo. Probado con tests Go sin ventana.

## Contrato (métodos; los DTO son structs Go simples con tags `json`)

- `State() State`: instalado o no; versión del manager y del binario instalado; idioma; clientes (los 14, con `kind` `hook + skill` / `skill` / `sin ruta de skill`, detectado, seleccionado); perfiles de Claude Code y Codex detectados y elegidos; proveedores (id, nombre, etapa `answer`/`search`, URL de `providers.go`, `configured bool`); PATH presente; acceso directo presente; rutas (`home`, `unicorn.toml`, `bin`, `models`). **Nunca** claves.
- `Apply(req ApplyRequest) error`: `ApplyRequest` = idioma, clientes, perfiles, proveedores elegidos con clave nueva opcional (`""` = conservar/reutilizar como hoy), `addPath`, `shortcut`. Arma `Plan` y llama `install()`. La clave viaja solo en esta llamada, se convierte en `sensitive` y no se registra ni se devuelve.
- `Uninstall() error`: `uninstall()` sin confirmación (la GUI confirma); si corre la copia, autoborrado y cierre de la app.
- `VerifyModels() error`, `Reapply() error` (plan desde lo guardado: clientes del registro, perfiles detectados, proveedores configurados).
- `Stats() Stats` y `Diagnostics() Diagnostics` (paso 03) y `SetShortcut(on bool) error` (paso 03).
- Progreso: `guiUI` (nuevo) implementa `UI`: `Info`/`Warn`/`Progress` emiten eventos Wails (`manager:log`, `manager:progress` con etiqueta, hecho, total); `Confirm` devuelve el valor por defecto (las confirmaciones las hace la GUI antes de llamar).
- Una operación a la vez: un mutex; una segunda llamada devuelve error "ocupado".

## Decisiones

- Detección: reusa `detect`, `registeredClients`, `defaultClients`, `env.claudeProfiles/codexProfiles`, el almacén de claves (solo existencia por id) e `installedBefore`.
- Errores al frontend con mensaje en el idioma elegido; nada de rutas de claves ni valores.

## Tareas

- [x] `service.go`, `guiUI`, DTOs; registrar el servicio en `application.New`.
- [x] Tests (`service_test.go`, nuevo) con `environment` de prueba y `keyring.MockInit()`: `State` sin instalación; `Apply` instala y `State` refleja clientes y proveedor `configured`; `Apply` con clave vacía conserva la guardada; la clave no aparece en `State` ni en eventos ni en `installations.json`; `Uninstall` limpia.
- [x] Generar bindings TS (`wails3 generate bindings`) en `frontend/bindings/`.

## Aceptación

- Requerido: `go test ./...` con los casos de arriba.
- Requerido: búsqueda de la clave de prueba en los eventos capturados y en `~/.unicorn` de prueba → sin coincidencias.

## Verificación

- `service.go` (`ManagerService`, `eventUI`, DTOs) con los métodos del contrato más `SetPath` y `SetLanguage`. `ClientState` lleva `hook` y `skill` en vez de `kind` (Devin tiene hook sin skill).
- `service_test.go`: estado sin instalación, `Apply` con clave reutilizada sin filtrarla a eventos/estado/archivos, clave faltante, perfil desconocido, modificar conserva y quita claves, estado tras instalar, reaplicar, una operación a la vez. `go test` ok.
- Bindings generados con `wails3 generate bindings -clean -ts -i -d frontend/bindings`.

Docs: instalador.md — tabla de métodos de `ManagerService`, eventos `manager:log`/`manager:progress`, AddPath/Shortcut en falso no quitan.

## Continuación

Hecho.
