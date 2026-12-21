# 04 · Progreso de la memoria de sesiones en su tarjeta

## Resultado

Al activar la memoria de sesiones, la tarjeta «Activar la memoria de sesiones» de Memorias › Sesiones pasa a mostrar el progreso. Se ven la fase y el porcentaje con su barra, y un «Ver detalle» que despliega el registro (`OperationLog`). Al terminar queda «Listo» o el error, en la misma tarjeta. «Calibrar de nuevo» en Avanzado › llama-server hace lo mismo en su tarjeta. La ventana sigue usable, y los avisos de que algo no se puede hacer mientras tanto siguen como hoy (cerrar o iniciar otra operación).

## Contexto

- `lib/app.svelte.ts`: `run(title, call, notice)`. `notice: true` muestra la operación en `OperationToast` (una esquina). `op` tiene `title`, `running`, `error`, `log` y `progress` (`label`, `done`, `total`).
- `components/OperationToast.svelte`: aviso flotante con porcentaje, «Ver detalle» y cerrar al terminar. `components/OperationLog.svelte`: el registro.
- `views/Sessions.svelte` `enable()` → `app.run(…, SessionsEnable, true)`. `views/LlamaArgs.svelte` `recalibrate()` → `app.run(…, SessionsRecalibrate, true)`.
- Hoy solo esas dos operaciones usan `notice`, según `instalador.md`.

## Decisiones

- `notice: boolean` pasa a ser `inline: boolean`: la operación no abre diálogo y la dibuja la vista que la lanzó.
- New `components/OperationInline.svelte`: lee `app.op`, con el mismo contenido que tenía el aviso (estado, barra de progreso, «Ver detalle» con `OperationLog` y «Listo» o error) pero en el flujo de la tarjeta.
- Sessions muestra `<OperationInline />` en la tarjeta de activación mientras `app.op?.inline` está activo o terminado sin cerrar, en lugar del botón «Activar». LlamaArgs hace lo mismo en su tarjeta, al lado de «Calibrar de nuevo».
- Si el usuario cambia de sección y vuelve, la operación sigue en `app.op` y la tarjeta la muestra de nuevo. Fuera de esas vistas no hay aviso flotante. Supuesto: mientras corre, el ítem «Memorias» del menú muestra un punto de actividad, para que se note que sigue trabajando.
- `OperationToast.svelte` se borra.

## Tareas

- [x] `lib/app.svelte.ts`: `notice` → `inline` (en el tipo, `run` y sus comentarios).
- [x] New `components/OperationInline.svelte`; borrar `OperationToast.svelte` y sacarlo de `App.svelte`.
- [x] `Sessions.svelte` y `LlamaArgs.svelte`: la operación en la tarjeta.
- [x] `Sidebar.svelte`: punto de actividad en Memorias con `app.op?.inline && app.op.running`.
- [x] `instalador.md`: «en una esquina (`OperationToast`)» pasa a «en la tarjeta que la lanzó (`OperationInline`)».

## Aceptación

- Requerido: `npm run check` y `npm run build`.
- Usuario:
  - Activar la memoria de sesiones: la tarjeta muestra la fase, el porcentaje y «Ver detalle», y no aparece nada flotante.
  - Se puede ir a otra sección y volver, y el progreso sigue ahí. Cerrar la app mientras corre muestra el aviso de siempre.
  - Al terminar, la tarjeta pasa al estado activo. Si falla, muestra el error.
  - «Calibrar de nuevo» en Avanzado › llama-server se comporta igual.

## Estado: done (2026-12-07)

- Checks: `npm run check` y `npm run build` ok.
- Ajustes técnicos: `inline: boolean` pasó a `place: Page | ''` (la página que muestra la operación), así el punto del menú sabe dónde. Instalados › «Usar este» también calibraba con aviso flotante; ahora muestra el progreso debajo de sus pestañas.

Docs: instalador.md › Servicio («En la ventana»). `app.run(…, place)` + `OperationInline`; se borró `OperationToast`.
