# 02. Accesos directos elegibles

Resultado: el último paso del asistente pregunta, con dos casillas, si se crea el acceso directo en el **menú del sistema** y en el **Escritorio**. Reaplicar y actualizar respetan la elección. El PATH sigue obligatorio y se muestra como hoy.

## Decisiones locales

- La elección viaja en `ApplyRequest` (nuevo: `Shortcuts struct{ Menu, Desktop bool }` o dos booleanos) → `Plan` → `installBase`. `createShortcut` recibe qué crear.
- Se persiste en `installations.json` (`installRegistry`, campo nuevo, por ejemplo `shortcuts: {"menu": true, "desktop": false}`). `appliedRequest` (usado por `Reapply`, y por `update` vía `currentState`) la lee de ahí. Si el campo falta, se crean los dos (predeterminado; no es una migración).
- Una casilla desmarcada **quita** el acceso existente de ese lugar (con `removeShortcutFile`) y lo saca del registro: reinstalar encima con un acceso desmarcado no deja el viejo.
- Predeterminado en el asistente: las dos **marcadas** (decisión abierta 1 del spec). En una instalación cortada que se retoma (`state.partial`, el asistente abre en el paso 3), las casillas muestran lo guardado en el registro.
- Fuera de alcance: cambiar la elección desde Configuración después de instalar (decisión abierta 2).
- `diagnostics.go`: un acceso no elegido se informa como "no elegido", no como faltante.
- Sin cambios en macOS y Linux más allá de respetar la elección: "menú" es `~/Applications/Unicorn Manager.app` o el `.desktop` de XDG, y "Escritorio" es su par.

## Tareas

- [x] Backend: `service.go` (`ApplyRequest`), `plan.go::newPlan`, `install.go::installBase`, `shortcut.go::createShortcut`, `registry.go` (campo y lectura), `state.go` (exponer la elección guardada en `State` para el asistente), `diagnostics.go`. Actualizar el comentario de `installBase` ("no son opcionales").
- [x] Frontend: `views/Wizard.svelte`, paso 3. Reemplazar la fila informativa "Acceso directo en el Escritorio y en el menú" por dos filas con `Toggle` (o casilla): "Acceso en el menú" y "Acceso en el Escritorio", con el destino `app.state?.bin`. Incluirlas en `app.request()` (`lib/app.svelte.ts`). Textos en es/en. Regenerar los bindings de Wails si cambia la firma.
- [x] Tests: instalar con `{Menu: true, Desktop: false}` crea solo el del menú y lo anota; `Reapply` no crea el del Escritorio; instalar con `Menu: false` sobre una instalación con ambos borra el del menú; sin campo en el registro se crean los dos.
- [x] Docs: `.litespec/docs/instalador.md` (flujo paso 4 y sección "PATH y acceso directo").

## Aceptación y verificación

- Requerido: `go test ./...`, `npm run check` y `npm run build`.
- Para la persona: instalar en Windows con solo el acceso del menú y comprobar el Menú Inicio y el Escritorio.

## Resultado

Hecho. `Shortcuts{Menu, Desktop}` en `ApplyRequest`, `Plan`, `State`, `Diagnostics` e `installRegistry.Shortcuts` (nil = los dos); `applyShortcuts` (en lugar de `createShortcut`) crea los elegidos, borra los no elegidos y guarda la elección; `appliedRequest` la toma de `State`. Asistente: dos `Toggle` en Confirmar (`Draft.shortcuts`). Diagnóstico: «no elegido». Tests: `TestShortcutChoiceIsKeptOnReapply`, `TestShortcutChoiceDefaultsToBoth`; los tests que instalan piden los dos accesos explícitamente. Pendiente de la persona: probar en la ventana real de Windows.

## Docs

`instalador.md` (flujo paso 5, «PATH y accesos directos»), `estado.md`, `README.md`.
