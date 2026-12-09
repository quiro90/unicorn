# 03 Frontend: edición en el popup, guardado diferido y Deshacer

## Resultado

En Memorias › Sesiones, el popup de un tema permite editar el título y las líneas de una nota con el flujo acordado en `spec.md` (lápiz, ✓/↶, una edición a la vez, 5 s con Deshacer, nada se pierde al cerrar), con el mismo aspecto que hoy.

## Requiere (paso 02)

`ManagerService.SessionsRenameTopic(topic, title)`, `ManagerService.SessionsEditNote(note, lines: SessionsLineEdit[])`; `SessionsLine.id`. Ambos fallan con corrida en curso o cambio inválido.

## Piezas (una responsabilidad cada una)

- **`lib/pending.svelte.ts` (nuevo): guardado diferido genérico.** Un cambio a la vez: `schedule({ text, commit, revert })` muestra el aviso con Deshacer y arranca un temporizador de 5 s propio (no depende del aviso); al vencer corre `commit`; si falla, corre `revert` y avisa el error. `undo()` cancela y corre `revert`. `flush()` corre `commit` ya (para el cierre). `active` (estado) bloquea otras ediciones. No sabe de sesiones.
- **`app.say` con acción opcional** (`app.svelte.ts`, `App.svelte`, `app.css`): `say(text, error?, action?: { label, run, ms })`; el `.toast` actual con un botón de texto a la derecha. Sin acción se comporta como hoy.
- **Cierre:** `app.unsaved` suma `pending.active` (así Go frena Alt+F4 y pregunta); `app.close()` primero hace `await pending.flush()` y sigue igual que hoy. Cerrar el popup o cambiar de página no toca lo pendiente.
- **`components/InlineEdit.svelte` (nuevo):** campo que hereda fuente, tamaño y color del texto que reemplaza, con el borde de los campos existentes (`--line`, radio 10px, fondo `#ffffffa0`/oscuro como `.control input` de Avanzado); Enter y Esc opcionales. Lo usan el título y cada línea.
- **`Modal`:** prop opcional `heading?: Snippet` que reemplaza el texto del título (se mantiene `title` para `aria-labelledby`).
- **`components/SessionsTopic.svelte` (nuevo):** el popup del tema que hoy está al final de `Sessions.svelte`, con el estado de edición: `editing: { kind: 'title' } | { kind: 'note', id } | null`, borrador y bloqueo `locked = editing || pending.active || running`. Al guardar: actualiza la vista en el momento, `pending.schedule` con `commit` = método de Go y luego recargar el tema y la lista (callback del padre), y `revert` = restaurar la vista anterior. `Sessions.svelte` solo lo abre y le pasa `running`, `forget` y la recarga.
- **Íconos nuevos** en `icons.ts`: `pencil` y `undo`, mismo trazo que los existentes. ✓ es el `check` existente.

## Reglas de la vista

- Nota en edición: ocultar la «x»; ✓ (Guardar, desactivado si todas las líneas quedan vacías o nada cambió) y ↶ (Cancelar). Solo las líneas vigentes son campos; las tachadas se ven como hoy.
- Título: lápiz `btn small` al lado; clic en el título también edita; Enter guarda, Esc cancela (Esc no debe cerrar el popup mientras se edita).
- Desactivados mientras `locked`: los demás lápices y todas las «x» (incluidas las de la lista de temas).
- Textos es/en con `app.t`, como el resto.

## Tareas

- [x] `pending.svelte.ts` y `say` con acción; cierre con `flush`.
- [x] `InlineEdit.svelte`, `heading` en `Modal`, íconos.
- [x] `SessionsTopic.svelte` y `Sessions.svelte` simplificado.
- [x] Docs: `instalador.md` (Memoria de sesiones: edición, 5 s con Deshacer, bloqueo, cierre).

## Aceptación

- Requeridos: `npm run check` y `npm run build` sin errores ni avisos.
- Revisión de código: ninguna regla de edición duplicada fuera del núcleo; `pending` sin referencias a sesiones; sin estilos nuevos que no salgan de variables o clases existentes.
- Prueba en la app (la hace el usuario): editar título y línea, esperar 5 s y reabrir; Deshacer antes de 5 s; intentar editar otra nota durante los 5 s (desactivado); cerrar la app durante los 5 s y verificar al reabrir; tema claro y oscuro.

## Resultados

- `lib/pending.svelte.ts` (`Pending`, recibe la app por constructor: no importa `app.svelte.ts` en tiempo de ejecución), `lib/errors.ts` (`errorText` movido; `app.svelte.ts` lo reexporta), `app.say(text, error, action, ms)` y `app.dismiss()`, botón `.toast-action`, `app.pending`, `unsaved` y `close` con `flush`. `components/InlineEdit.svelte` (textarea que crece; estilo de campo compartido en `app.css` con `.inline-edit`), `heading` en `Modal`, íconos `pencil` y `undo`. `components/SessionsTopic.svelte` con la edición; `Sessions.svelte` solo lo abre (`correct` agenda el cambio) y usa `busy` en todos los borrados.
- `npm run check`: 0 errores, 0 avisos; `npm run build` ok. Prueba en la app: pendiente (usuario).

Docs: instalador.md › Memoria de sesiones — lápiz en el título y en cada nota, una edición a la vez, `lib/pending.svelte.ts` guarda a los 5 s con Deshacer, el cambio pendiente vive en la app y `app.close` lo guarda antes de cerrar.
