# 02 Svelte: componentes y helpers compartidos

Estado: done · Requiere: 01 (los mismos archivos)

## Resultado

Las vistas no repiten bloques: cada patrón que hoy se copia vive en un solo componente o helper, y las vistas solo dicen qué es lo propio. El comportamiento y los textos quedan iguales.

## Duplicaciones (base `fcba23f`) y qué las reemplaza

| Patrón | Dónde se repite | Reemplazo (nuevo) |
|---|---|---|
| Diálogo de confirmación: estado `confirm`, `ask()` y el mismo `<Modal>` con Cancelar y Confirmar (`danger` → `btn danger`, si no `primary`) | `views/Installed.svelte` (24, 45, 200-209), `views/Memory.svelte` (26, 69, 266-…), `views/Sessions.svelte` (32, 86, 346-…) | `components/ConfirmDialog.svelte` y el tipo `Confirmation = { title, text, label, danger?, action }`. La vista guarda `let confirm = $state<Confirmation \| null>(null)` y renderiza `<ConfirmDialog bind:request={confirm} />`. El diálogo limpia `request` antes de correr `action`. Lo que cada vista hace después (`refresh`, `load`) va dentro de su `action`. |
| Ejecutar una acción y mostrar el error en el toast (`call`) | `Installed` (49), `Memory` (57), `Sessions` (76), `LlamaArgs` (31) | `attempt(action, done?) → Promise<boolean>` en `lib/actions.ts`. Cada vista deja un `call` de una línea solo si encadena `refresh`. |
| `try { x = await … } catch { app.say(errorText(err), true) }` para cargar datos | `Installed.refresh`, `Memory.refresh`/`load`, `Sessions.refresh`/`load`/`show`, `NextSteps.copy`, `Advanced` y `LlamaArgs` | Usa el mismo `attempt`. |
| Pestañas: `role="tablist"` con botones `aria-selected`/`active` e ícono | `views/Advanced.svelte` (276), `Installed.svelte` (104), `Memory.svelte` (134) | `components/Tabs.svelte`: `tabs: { id, icon, label }[]`, `bind:value`. |
| Explorador paginado de proyectos: `project`, `filter`, `offset`, `listing`, `open`, `closeProject`, `load`, `search` con espera de 200 ms, `page(±1)` y `PAGE = 25` | `Memory.svelte` (21-25, 73-103) y `Sessions.svelte` (26-30, 106-145) | `lib/listing.svelte.ts` (nuevo): una clase `ProjectListing<T>` que recibe `fetch(project, filter, offset, limit)` y expone el estado y esas acciones. Sessions conserva lo propio (`topic`, `show`). |
| Consulta periódica mientras corre (`timer` con `setInterval`, que se limpia al terminar y en `onDestroy`) | `Memory.refresh` (cada 1 s), `Sessions.refresh` (cada 3 s) | Un helper `poll(running, refresh, ms)` en `lib/` o en el mismo `listing.svelte.ts` si queda más simple. *Se toma solo si deja las dos vistas más cortas que hoy; si no, queda como está y se anota.* |
| Tarjeta «Espacio»: `usedPct`, barra `split`, texto, «Tope: N MB · Ajustar en Avanzado» y botón Vaciar | `Memory.svelte` (175-189) y `Sessions.svelte` (263-276) | `components/SpaceCard.svelte`: `size`, `budgetMb`, `text` y `onEmpty`. El enlace «Ajustar en Avanzado» (también en `Sessions` 253) pasa a ser un snippet o componente chico, `AdvancedLink`. |
| Tarjeta «Proyectos»: encabezado con buscador y «Ningún proyecto coincide» | `Memory.svelte` (193-…) y `Sessions.svelte` (281-…) | Se evalúa junto con `ProjectListing`. Se extrae solo el encabezado si las filas difieren demasiado. |
| `percent` de la operación | `OperationLog.svelte:6` y `OperationInline.svelte:14` | `percent(op)` exportado de `lib/app.svelte.ts`, junto a `Operation`. |
| `INTERVALS = [5, 15, 30, 60]` | `Sessions.svelte:19` y `Advanced.svelte:23` | Una constante exportada (`lib/sessions.ts` nuevo, o junto a `fmt`). Se borra el comentario «los mismos valores que ofrecía…». |
| Botón «Abrir administrador» / «Volver a abrir el administrador» con `app.opening` y `app.openError` | `Update.svelte:57` y `Wizard.svelte:177` | `components/OpenManagerButton.svelte`, que incluye el aviso de error `openError`. |
| Lista de perfiles de los tres clientes (`d.claude`, `d.codex`, `d.minimax` con su `has(...)`) | `Wizard.summary` (71), `app.svelte.ts` `#agentsDiffer` y `resetDraft` | Una tabla `PROFILE_CLIENTS = [['Claude Code','claude','claudeProfiles'], …]` en `app.svelte.ts`, que recorren las tres funciones. |

Otros puntos:

- Comentario desactualizado: `OperationModal.svelte:3` cita «OperationToast», que no existe. Se corrige.
- `app.svelte.ts`: `openInstalled` está entre los campos de estado (80-97). Se mueve junto a los demás métodos, para dejar arriba el estado y abajo las acciones.

## Decisiones

- Componentes en `components/`, helpers sin marcado en `lib/`. Nada de stores nuevos: el estado sigue en `app` o en la vista.
- Los textos bilingües siguen saliendo de la vista (`app.t`). Los componentes nuevos los reciben ya traducidos, salvo «Cancelar», «Cerrar» y «Ajustar en Avanzado», que son siempre iguales.
- `Advanced.svelte` (471 líneas) no se divide en este paso: su tamaño viene del catálogo de textos (`texts`), que es dato. Solo pasa a usar `Tabs` y `attempt`.

## Tareas

- [x] **`lib/actions.ts`:** `attempt`. Reemplazar los `call` y los `try/catch` de carga en las vistas listadas.
- [x] **Diálogo de confirmación:** `ConfirmDialog.svelte` y `Confirmation`; migrar `Installed`, `Memory` y `Sessions`. Revisar si `ProviderRows` (`confirmResetAll`), `LlamaArgs` (`confirmCalibrate`), `Advanced` (`confirmReset`) y `Settings` (`confirmUninstall`) quedan más simples con él. Se migran los que sí; `Settings`, con su vista previa amplia, puede quedar como está.
- [x] **`Tabs.svelte`:** migrar `Advanced`, `Installed` y `Memory`.
- [x] **`lib/listing.svelte.ts`** (`ProjectListing`): migrar `Memory` y `Sessions`. Evaluar `poll` según la regla de la tabla.
- [x] **`SpaceCard.svelte` y el enlace a Avanzado:** migrar `Memory` y `Sessions`.
- [x] **Constantes y botones compartidos:**
  - `percent` en un solo lugar;
  - `INTERVALS` compartido;
  - `OpenManagerButton`;
  - `PROFILE_CLIENTS`.
- [x] **Limpieza:** el comentario de `OperationModal` y el orden de `app.svelte.ts`. Borrar los imports que queden sin uso.

## Aceptación

- Requerido: `npm run check && npm run build` sin errores ni avisos.
- Requerido: `grep -rn "async function call\|let confirm = \$state<{" src` sin resultados, y `role="tablist"` solo en `Tabs.svelte`.
- Prueba del usuario en la app:
  - **Memorias:** cambiar de pestaña, abrir un proyecto, filtrar, pasar de página, vaciar (Cancelar y Confirmar).
  - **Instalados:** borrar un llama-server propio y cancelar.
  - **Avanzado:** cambiar de pestaña y restablecer.
  - **Sesiones:** activar, con el diálogo de confirmación.

## Cómo quedó

- **Archivos nuevos en `lib/`:**
  - `attempt` (en `actions.ts`);
  - `listing.svelte.ts` (`ProjectListing`, `PAGE`);
  - `poll.ts` (`Poller`: `keep(running)` devuelve `true` justo cuando terminó; Memorias recarga lo abierto en ese momento);
  - `sessions.ts` (`SESSION_INTERVALS`);
  - en `app.svelte.ts`: `PROFILE_CLIENTS`, `chosenProfiles`, `selectedPaths` y `percent`.
- **Componentes nuevos:** `ConfirmDialog` (con el tipo `Confirmation`), `Tabs`, `Pager` (rango y Anterior/Siguiente, que también estaba duplicado), `SpaceCard`, `AdvancedLink` y `OpenManagerButton`.
- **Migrados:**
  - `ConfirmDialog`: `Installed`, `Memory`, `Sessions`, `Advanced`, `ProviderRows` y `LlamaArgs`.
  - `Tabs`: `Advanced`, `Installed` y `Memory`.
  - `attempt`: todas las vistas.
  - `PROFILE_CLIENTS`: `AgentCards`, `Wizard` y `#agentsDiffer`.
- **Limpieza:**
  - Se borraron las reglas `.tabs` que `Advanced.svelte` copiaba de `app.css`.
  - `.link` pasó a `app.css`: solo estaba en el `<style>` de `Sessions`, así que en `Memory` y `Advanced` el enlace salía sin subrayado.
  - Se corrigió el comentario de `OperationModal`, y `openInstalled` pasó junto a los demás métodos.

## Desvíos y decisiones

- **`call` queda en tres vistas** (`Memory`, `Sessions` y `LlamaArgs`) como `attempt` + `refresh`, que es lo propio de cada vista. El criterio de aceptación `grep "async function call"` se reemplaza por este.
- **`Settings` conserva su diálogo propio:** muestra la vista previa de la desinstalación en un diálogo ancho. Los `try/catch` que quedan en `Advanced` (`load` con `loadError`, `save` que junta los fallos) y en `Settings` (`previewError`) guardan el error en la vista, no en el aviso, y no son el patrón de `attempt`.
- **Tarjeta «Proyectos»:** no se extrae, porque las filas difieren por completo entre las dos memorias y el encabezado es de 3 líneas.
- **`Installed.use`:** ahora calibra solo si se pudo guardar el servidor nuevo. Antes calibraba igual, y medía el anterior.
- **Diferencias visuales menores:**
  - el botón de confirmar ya no lleva ícono (antes «Vaciar» y «Restablecer» tenían uno);
  - «Abrir administrador» lleva flecha también en Actualizar.
- `resetDraft` y `request()` siguen con los tres campos explícitos: `ApplyRequest` los tipa por nombre, y recorrer la tabla ahí haría perder el tipado.

## Resultado de checks

- `npm run check`: 0 errores y 0 avisos (190 archivos). `npm run build`: ok (2026-12-09).
- `role="tablist"` solo aparece en `Tabs.svelte`. Ya no quedan estilos en línea con margen o color fijo.
- La prueba en la app la hace el usuario (pasos en Aceptación).

Docs: none. Es organización interna del frontend del Manager; no cambia ningún flujo documentado.
