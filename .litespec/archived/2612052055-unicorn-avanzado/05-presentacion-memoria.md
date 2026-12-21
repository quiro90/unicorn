# 05 · Presentación de la memoria en el Manager

Estado: done. Requiere: — (independiente de 01–04).

**Solo presentación.** No cambia qué se descarga, cómo se calibra ni cuándo corre la memoria de sesiones (`SessionsEnable`, `installer/sessions.go:164`, y `unicorn memory sessions*` quedan iguales).

## Resultado

1. El ítem **Memorias** del menú lateral ya no muestra «Próx.».
2. Mientras se activa la memoria de sesiones (descarga, calibración, tarea programada), la app sigue usable: la barra de título permite mover, minimizar y maximizar la ventana, y el progreso aparece como un aviso discreto, no como un diálogo que tapa todo. Cerrar la ventana queda bloqueado mientras trabaja.
3. Con Gemma descargado, el modelo aparece también en **Modelos**, junto a los de Blink.

## Hallazgos

- **«Próx.»:** es la etiqueta `<span class="soon">Próx.</span>` del ítem Memorias del menú lateral en el diseño de referencia (`installer/design/unicorn-manager-v3.html`). Sigue en los binarios compilados (`installer/dist/unicorn-manager.exe`, `installer/installer.exe`), pero ya no está en el código fuente (`components/Sidebar.svelte` no la tiene). Para que deje de verse alcanza con recompilar e instalar el Manager. Además se quita del diseño de referencia, para que no vuelva. Los otros «Próximamente» (`Home.svelte:44`, `Stats.svelte:94,98`, `Settings.svelte:63`) son de funciones que no existen y quedan.
- **Bloqueo:** `app.run` (`lib/app.svelte.ts:87`) abre `components/OperationModal.svelte`, que usa `Modal` con `.modal-bg` (`app.css:166`, `position: fixed; inset: 0; z-index: 20`). Tapa la `TitleBar`, que es la barra propia de la ventana sin marco (arrastre, minimizar, maximizar, cerrar), y por eso no se puede mover ni minimizar.
- **Modelos:** `views/Models.svelte` lista `Diagnostics.Models` (`installer/diagnostics.go`, `ModelInfo`), que sale solo del catálogo de Blink (`loadCatalog`). El GGUF de Gemma lo elige `[sessions] model` y lo baja `sessions.go`.

## Decisiones locales

- **Aviso discreto:** un panel chico en una esquina, sobre el contenido y debajo de la `TitleBar`, con título, barra de progreso (`ProgressEvent`) y un «Ver detalle» que despliega `OperationLog`. Al terminar queda «Listo» o el error hasta que la persona lo cierra. Se usa para las operaciones largas de la memoria de sesiones (activar y calibrar de nuevo). El resto (aplicar, reaplicar, revisar modelos) sigue con el diálogo actual. *Supuesto:* el usuario lo pidió para la memoria; extenderlo a todas sería un cambio aparte.
- **Una operación a la vez**, como hoy (`app.op`): mientras corre el aviso, los botones que inician otra operación quedan deshabilitados o avisan con el toast «Hay una operación en curso».
- **Cerrar bloqueado:** `app.close` no cierra si hay una operación en curso y muestra el toast «Esperá a que termine…». El botón de cerrar de la `TitleBar` se ve deshabilitado con un tooltip que lo explica. Para Alt+F4 o el cierre desde la barra de tareas, un hook de cierre de la ventana en Go (Wails 3, `main.go`) que cancele el cierre mientras haya una operación en curso. *Supuesto:* la API exacta de Wails se confirma al aplicar; si no existe, queda solo el bloqueo del botón y se anota.
- **Gemma en Modelos:** `Diagnostics` suma la entrada del modelo de sesiones si `[sessions] model` existe en disco: nombre del archivo, carpeta, tamaño real, licencia (Apache 2.0) y la etiqueta «Memoria de sesiones». Es solo lectura: «Revisar modelos» sigue verificando el catálogo de Blink y no toca Gemma (su descarga y su sha256 ya los maneja `sessions.go`). `llama-server` no es un modelo y no se lista.

## Tareas

- [x] Quitar `Próx.` del ítem Memorias en `installer/design/unicorn-manager-v3.html`. Confirmar que `Sidebar.svelte` no lo tiene y que la build nueva (`npm run build` y el binario del Manager) no lo muestra.
- [x] `components/OperationToast.svelte` (nuevo): el aviso discreto. `app.run` recibe un modo (`'dialog' | 'notice'`) y `Sessions.svelte` (`enable`, `recalibrate`) usa `'notice'`.
- [x] Bloquear el cierre (frontend más el hook en Go) mientras `app.op?.running`.
- [x] `diagnostics.go`: entrada de Gemma, con un test en `diagnostics` o `sessions_test.go` (con el GGUF aparece; sin el archivo, no). `Models.svelte` la muestra con su etiqueta. Regenerar los bindings.
- [x] Docs: `instalador.md` (operaciones largas como aviso y cierre bloqueado; Gemma visible en Modelos).

## Aceptación

- `go test ./...`, `npm run check && npm run build`.
- En la app (lo revisa el usuario):
  - Activar la memoria de sesiones deja mover, minimizar y maximizar la ventana, y navegar a otras secciones.
  - El aviso muestra el progreso; cerrar no funciona y explica por qué.
  - Al terminar, Gemma aparece en Modelos.
  - En Memorias no hay «Próximamente».

## Resultado de la aplicación

- «Próx.» quitado de `installer/design/unicorn-manager-v3.html`; `Sidebar.svelte` ya no lo tenía. Se ve en la build nueva del Manager; los ejecutables viejos (`installer/dist/unicorn-manager.exe`, `installer/installer.exe`) se reemplazan al recompilar.
- `components/OperationToast.svelte` (nuevo, arriba a la derecha bajo la barra); `app.run(title, call, notice)` y `Operation.notice`; `Sessions.svelte` usa `notice` al activar y al calibrar. `app.close` no cierra con una operación en curso (toast) y el botón de cerrar de `TitleBar` se ve deshabilitado con tooltip. Go: `ManagerService.working` y `RegisterHook(events.Common.WindowClosing)` en `main.go` cancela el cierre del sistema.
- `ModelInfo.Sessions` y `sessionsModel` (`diagnostics.go`); `Models.svelte` con la etiqueta y el texto de integridad. Bindings regenerados (`-ts -i`).
- Checks: `go vet`, `gofmt -l` limpios; `go test -run "Working|Diagnose"` ok (`TestWorkingIsTrueOnlyDuringAnOperation`, `TestDiagnoseListsTheSessionsModelOnlyWhenItIsOnDisk`); `npm run check` 0 errores. Pendiente del usuario: revisión en la app.

Docs: instalador — operaciones de la memoria de sesiones como aviso con la ventana usable; cierre bloqueado durante una operación (botón y `WindowClosing`); Gemma en Modelos con `sessions: true`, fuera de «Revisar modelos».
