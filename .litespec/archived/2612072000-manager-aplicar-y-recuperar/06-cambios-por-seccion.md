# 06 · Cambios sin aplicar por sección

**Resultado.** Agentes y Servicios API siguen compartiendo un borrador y un solo **Aplicar cambios** (aplica todo junto, a propósito), pero la persona ve antes de pulsarlo qué secciones tienen cambios. Sin cambios, el botón está deshabilitado.

**Punto de partida.** `draftDirty` ([app.svelte.ts:110-124](../../../installer/frontend/src/lib/app.svelte.ts)) es uno solo; las dos páginas muestran el mismo «Cambios pendientes de aplicar» ([Agents.svelte:14](../../../installer/frontend/src/views/Agents.svelte), [Api.svelte:14](../../../installer/frontend/src/views/Api.svelte)). El botón está habilitado aunque no haya nada que aplicar (antes de 01, eso reinstalaba todo).

**Tareas**

- [x] Partir `#draftDiffers` en `agentsDirty` (clientes y perfiles) y `apiDirty` (proveedores, claves nuevas, modelo/URL); `draftDirty = agentsDirty || apiDirty`. Sin duplicar la comparación: una función `differs` compartida.
- [x] En cada página: «Cambios sin aplicar» si es la propia, y «También hay cambios en Agentes/Servicios API» (enlace a la otra) si es la otra. **Aplicar cambios** deshabilitado sin `draftDirty`.
- [x] `Sidebar.svelte`: un punto en Agentes y en Servicios API cuando su sección tiene cambios (distinto del punto de operación en curso).
- [x] `UnsavedDialog`: nombrar las secciones con cambios.
- [x] Docs: `instalador.md` §Cambios sin aplicar.

**Comprobaciones.** `npm run check` y `npm run build`. En ventana real: marcar un agente, ir a API (aviso y punto), aplicar desde API (se guardan ambos), volver sin cambios (botón deshabilitado).
