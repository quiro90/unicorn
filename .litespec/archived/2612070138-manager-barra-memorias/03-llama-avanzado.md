# 03 · llama-server en Avanzado

## Resultado

La pantalla Avanzado suma una tercera pestaña, **llama-server**, con lo que hoy está en el `<details>` «Avanzado» al final de Memorias › Sesiones: flags editables con Guardar, la línea «Calibrado», las pruebas de calibración, «Volver a lo calibrado» y «Calibrar de nuevo». Si la memoria de sesiones está desactivada, la pestaña se ve deshabilitada y una línea dice por qué. En Sesiones, ese bloque desaparece.

## Contexto

- `views/Sessions.svelte` (`{#if enabled}<details …>`): usa `argsText`, `status.args`, `status.calibrated`, `status.trials`, `running` y `recalibrate()`. Este último pide confirmación y corre `app.run(…, ManagerService.SessionsRecalibrate(), true)`. También usa `ManagerService.SessionsSetArgs(argsText)` y `SessionsResetArgs()`. `enabled` y `running` salen de `SessionsStatus`.
- `views/Advanced.svelte`: `type Tab = 'search' | 'web'` y pestañas `.tabs`. Las tarjetas se generan desde el catálogo de `unicorn settings` y se guardan juntas con «Guardar» y `SetAdvanced`. Los flags de llama-server **no** son parte de ese catálogo: tienen su propio guardar.

## Decisiones

- Componente nuevo `views/LlamaArgs.svelte`, con el bloque que se mueve. Carga su propio `SessionsStatus` y tiene su `call`, su `confirm` y su `Modal`. Así no se agranda `Advanced.svelte` y `Sessions.svelte` pierde ese código.
- `Advanced.svelte`: `Tab = 'search' | 'web' | 'llama'`. La pestaña llama-server tiene `disabled` y `title` cuando la memoria de sesiones no está activa. El estado activo se lee con `ManagerService.SessionsStatus()` al montar la pantalla. Con la pestaña elegida, no se muestran la advertencia general ni la barra «Guardar/Restablecer todo» del catálogo, porque no aplican. Supuesto: queda una nota propia, «Los flags se guardan en `[sessions] args` de unicorn.toml. El llama-server se cambia en Instalados.».
- Deshabilitada = visible, gris y no clickeable. Al pasar el mouse dice «Activá la memoria de sesiones en Memorias › Sesiones para ajustar llama-server». Si la memoria se desactiva con la pestaña abierta (por ejemplo, en otra ventana), se vuelve a «Búsqueda y lectura» al recargar.
- `Ctrl+N` y el orden del menú no cambian: es una pestaña dentro de Avanzado, no una página nueva.

## Tareas

- [x] New `views/LlamaArgs.svelte` con el bloque movido desde `Sessions.svelte`.
- [x] `views/Advanced.svelte`: pestaña `llama` (deshabilitada sin memoria de sesiones, con `title`), que renderiza `<LlamaArgs />`; ocultar la advertencia y la barra de guardado del catálogo en esa pestaña.
- [x] `views/Sessions.svelte`: borrar `<details>` Avanzado, `argsText`, `recalibrate` y los estilos `details …` que queden sin uso.
- [x] `.litespec/docs/instalador.md`: en `[sessions]`, «Avanzado (al final de la subpestaña)» pasa a «Avanzado › llama-server». También la línea de la pantalla de Sesiones y la sección Avanzado.

## Aceptación

- Requerido: `npm run check` y `npm run build` sin errores.
- Usuario (ventana real):
  - Con la memoria de sesiones desactivada, Avanzado muestra la pestaña llama-server gris, no se puede elegir y el tooltip explica cómo activarla.
  - Activada: la pestaña abre los flags actuales. Cambiar los flags y Guardar muestra «Guardado» y se ve en `[sessions] args`. «Volver a lo calibrado» restaura. «Calibrar de nuevo» pide confirmación y corre con el aviso de operación.
  - En Memorias › Sesiones ya no aparece «Avanzado».

## Estado: done (2026-12-06)

- Checks: `npm run check` y `npm run build` ok.
- Nota: la advertencia general y la barra Guardar del catálogo se ocultan en la pestaña llama-server. El tooltip va en un `span` que envuelve al botón, porque un botón deshabilitado no recibe el mouse.

Docs: instalador.md › Avanzado y Memoria de sesiones. `LlamaArgs.svelte`, pestaña siempre visible y deshabilitada si `SessionsStatus.enabled` es falso.
