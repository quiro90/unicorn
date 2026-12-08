# 03 · Instalación completa recién al final y reintento

**Resultado.** Una primera instalación cuenta como hecha solo cuando terminó todos sus pasos. Si se corta (por ejemplo, en la descarga de modelos), al reabrir cualquiera de los dos Manager vuelve el asistente con lo ya guardado, y **Reintentar** la termina reutilizando lo verificado. Las claves escritas no se pierden.

**Punto de partida.**
- `installedBefore` = existe `bin/unicorn` ([registry.go:94](../../../installer/registry.go)). El binario se copia al principio, así que tras un fallo el estado dice «instalado».
- Con instalación, lo elegido sale del registro ([state.go:77-79](../../../installer/state.go)); si el fallo fue antes de skills y hooks, queda vacío. Al reabrir: el administrador sin agentes, o **Reinstalar** con cero clientes (`appliedRequest`).
- Las claves se escriben después de los modelos: un fallo de descarga las pierde (estaban solo en el borrador).
- El asistente interrumpido ofrece **Volver al resumen**; **Reintentar** solo existe en el reemplazo ([Wizard.svelte:156](../../../installer/frontend/src/views/Wizard.svelte)).

**Tareas**

- [x] `installations.json` pasa a `{ "completed_at": <unix|null>, "items": [...] }`. `install()` escribe `completed_at` como último paso; `installedBefore` pasa a ser «registro con `completed_at`». Renombrar a `installationComplete` si se lee mejor. Sin lector del formato viejo.
- [x] Orden de `install()` en la primera instalación: claves → programas → base (sin modelos) → skills/hooks/prune → modelos → `completed_at`. Las claves se guardan primero porque son lo único que no se puede recuperar del equipo. Antes de mover los modelos detrás de los hooks, comprobar qué hace el CLI si el hook lo llama sin Blink (búsqueda léxica sin reordenar o error); si falla, dejar modelos antes de skills/hooks y conservar solo «claves primero».
- [x] `State` distingue `installed` (completo) de `partial` (hay binario o registro sin `completed_at`). Con `partial`, la ventana abre el asistente en Confirmar con lo elegido: agentes y perfiles del registro (o los detectados si está vacío) y proveedores con clave en el almacén. Un ejecutable externo con `partial` también abre el asistente (no **Reinstalar** con lo aplicado).
- [x] En la pantalla de error de la primera instalación: **Reintentar** (vuelve a llamar a `Install` con el mismo pedido) junto a **Volver al resumen**.
- [x] El mensaje de error de descarga dice qué quedó verificado y que reintentar no vuelve a bajar lo que ya está (`fileMatches`). Hecho en la pantalla de error del asistente, no en el texto de Go.
- [x] Docs: `instalador.md` §Flujo (instalación interrumpida) y `estado.md` (formato del registro).

**Comprobaciones.** Test Go: `env.models` falla en la primera instalación → claves en el almacén, registro sin `completed_at`, `State` con `partial` y los clientes elegidos; un segundo `Install` con `models` correcto deja `completed_at` y `installed`. Test de `Update`/`OpenInstalled` con `partial`: no reemplaza con cero clientes. En ventana real: cortar la red durante la descarga, cerrar y reabrir el instalado y el descargado.
