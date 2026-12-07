# 03 · Un solo Aplicar y aviso de cambios sin aplicar

## Resultado

- **Agentes y Servicios API:** queda solo «Aplicar cambios», arriba, en `Heading`. La barra inferior (`ApplyBar.svelte`: «Descartar cambios» + «Aplicar cambios») desaparece.
- **Avanzado:** «Guardar» (y «Descartar cambios» y el contador «N cambios sin guardar») sube junto al título. «Restablecer todo» queda abajo, porque no es guardar.
- **Al cerrar la app** con cambios sin aplicar (en Agentes o API) o sin guardar (en Avanzado), por la cruz, Alt+F4 o la barra de tareas, aparece el diálogo «La app se va a cerrar y hay cambios sin aplicar». Tiene tres opciones: **Descartar** (cierra sin aplicar), **Aplicar** (aplica o guarda y cierra si salió bien) y **Cancelar** (vuelve a la app).
- **Al salir de Avanzado** con cambios sin guardar (menú lateral o Ctrl+N), aparece el mismo diálogo con «Descartar» (sale), «Guardar» (guarda y sale) y «Cancelar».

## Contexto

- `views/Agents.svelte` y `views/Api.svelte`: `Heading` con `action()` = `applyDraft`, y `<ApplyBar />` al final.
- `lib/app.svelte.ts`: `draft` (compartido; sobrevive al cambio de sección), `resetDraft()` y `close()` (cierra con `Window.Close()`, salvo que haya una operación en curso).
- `lib/actions.ts`: `applyDraft`.
- `views/Advanced.svelte`: `draft` local (`SvelteMap`), `pending`, `save()` y la barra `.foot` inferior.
- `main.go`: `WindowClosing` → `if service.working() { e.Cancel() }`. `service.go`: `working()`. Los eventos con tipo se registran en `init()` (`application.RegisterEvent`).
- La navegación cambia `app.page` en `Sidebar.svelte` y `App.svelte` (Ctrl+N).

## Decisiones

- **Qué está sin aplicar:** `app.unsaved` (derived) es verdadero si el `draft` de la app difiere de lo aplicado, o si una vista registró un borrador propio. Avanzado registra el suyo con `app.guard = { dirty, save, discard }` mientras está montada.
- **Go:**
  - `SetUnsaved(on bool)` guarda la marca (protegida, como `working`).
  - `WindowClosing`: si `working()`, cancela, como hoy. Si hay cambios sin aplicar, cancela y emite `close-requested` (new, `RegisterEvent`).
  - La ventana sincroniza la marca con un `$effect` sobre `app.unsaved`.
  - Para cerrar de verdad, la ventana primero llama a `SetUnsaved(false)` y después a `Window.Close()`.
- **Un único diálogo** (new `components/UnsavedDialog.svelte`), que abren tanto `close()` como el evento de Go y el cambio de página.
- **Aplicar desde el diálogo:** usa `applyDraft` o `guard.save`. Si falla, no cierra: queda el error de la operación.
- `applyDraft` en Agentes y API corre una operación con su diálogo de progreso. El cierre se hace cuando termina bien.
- `ApplyBar.svelte` se borra.
- Supuesto: el asistente de instalación (`Wizard`) no usa el aviso, porque ahí no hay nada aplicado todavía.

## Tareas

- [x] Go: `SetUnsaved`, marca en `ManagerService`, `WindowClosing` y evento `close-requested`, más un test de servicio (la marca y `closeBlocked()`, si se extrae la decisión a una función testeable).
- [x] Regenerar los bindings TS (`wails3 generate bindings`, como en specs anteriores) y versionarlos.
- [x] `lib/app.svelte.ts`: `unsaved`, `guard`, sincronización con Go, `requestClose()` y `requestPage(p)`; `close` pasa por `requestClose`.
- [x] New `components/UnsavedDialog.svelte`; montarlo en `App.svelte`, que escucha `close-requested`.
- [x] `Sidebar.svelte` y `App.svelte` (Ctrl+N): cambiar de sección con `app.requestPage`.
- [x] `Agents.svelte` y `Api.svelte`: quitar `<ApplyBar />`; borrar `views/ApplyBar.svelte`.
- [x] `Advanced.svelte`: los botones de guardado arriba (`Heading` `action`), registrar y quitar el `guard` al montar y desmontar.
- [x] `instalador.md`: Servicio (`SetUnsaved`, cierre) y Ventana (aviso).

## Aceptación

- Requerido: `npm run check`, `npm run build`, `gofmt -l .`, `go vet ./...` y `go test ./...`.
- Usuario:
  - Desmarcar un agente y cerrar con la cruz: aparece el aviso. Cancelar no cierra; Descartar cierra; Aplicar aplica y cierra.
  - Lo mismo con Alt+F4 y con la barra de tareas.
  - Sin cambios, cierra directo.
  - En Avanzado, cambiar un valor e ir a Resumen: aparece el aviso. Guardar guarda y navega; Descartar navega sin guardar.
  - Agentes y API ya no tienen la barra de abajo.

## Estado: done (2026-12-07)

- Checks: `go test ./...` (nuevo `TestClosingWaitsForOperationsAndAsksForUnsavedChanges`), `gofmt` y `go vet` ok; bindings regenerados (`SetUnsaved`, evento `ManagerCloseRequested`); `npm run check` y `npm run build` ok.
- Ajustes técnicos: la decisión de cierre quedó en `ManagerService.closing()`; el diálogo se cierra mientras aplica, para que se vea el progreso (si falla, la app queda abierta con el error); `applyDraft` devuelve si salió bien. Avanzado registra `app.guard` con un `$effect`.

Docs: instalador.md › Servicio («Cambios sin aplicar») y Avanzado. `SetUnsaved` + `closing()` + `manager:close-requested`; `UnsavedDialog`; un solo Aplicar o Guardar arriba.
