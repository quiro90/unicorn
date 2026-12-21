# 02 · Borrar claves solo por pedido explícito

**Resultado.** Una clave se borra del almacén únicamente cuando la persona quitó ese proveedor en la ventana. Si el almacén no se puede leer, la ventana lo dice y no ofrece el proveedor como «sin configurar».

**Punto de partida.**
- `readKey` ([keys.go:17](../../../installer/keys.go)) devuelve `""` ante cualquier error; `keyStored` igual.
- `State` marca `configured: keyStored(id)` ([state.go:113](../../../installer/state.go)); `resetDraft` arma `draft.providers` con eso ([app.svelte.ts:150](../../../installer/frontend/src/lib/app.svelte.ts)).
- `installKeys` borra toda clave guardada cuyo proveedor no vino en el pedido ([keys.go:56-64](../../../installer/keys.go)).
- Secuencia del fallo: almacén falla al cargar → proveedor sin marcar → se recupera → Apply en Agentes → la clave se borra.
- Duplicidad: las claves también se anotan en `installations.json` (`kindKey`) y `stillInstalled` consulta el almacén por cada una ([registry.go:44](../../../installer/registry.go)), aunque `detect` ya recorre todas las claves de `providers` para desinstalar.

**Tareas**

- [x] `readKey(id) (string, error)`: `ErrNotFound` → `"", nil`; otro error → se propaga. `keyStored` desaparece o devuelve también el error; revisar sus usos (`state.go`, `uninstall.go`, `registry.go`).
- [x] `State`: si la lectura falla, `keysError` (texto) y los proveedores quedan con `configured` desconocido. La página API muestra un aviso arriba («No se pudo leer el almacén seguro: …; Reintentar») y deshabilita Aplicar cambios mientras dure; Agentes también lo deshabilita si hay `keysError`.
- [x] `ApplyRequest.Remove []string`: proveedores que estaban configurados al cargar y la persona desmarcó (lo calcula la ventana desde `state.providers` y `draft.providers`). `installKeys` borra solo esos; ningún borrado por ausencia. `Reapply` y `Update` no borran claves.
- [x] Quitar `kindKey` del registro: `installations.json` guarda skill, hook y acceso directo. Las claves se consultan siempre en el almacén (`State`, `detect`). Actualizar `estado.md`.
- [x] Docs: `instalador.md` §Claves (quitar un proveedor y aplicar borra su clave; un error del almacén bloquea aplicar).

**Comprobaciones.** Test Go: `keyring.MockInitWithError(err)` → `State` informa `keysError` y `Apply` con proveedores sin `Remove` no borra nada tras `keyring.MockInit()` con la clave guardada. Con `Remove: [nombre]` la clave se borra. `TestApplyKeepsKeysInTheStoreOnly` y `TestMissingStoreFailsAndWritesNoKey` siguen pasando. El registro escrito no contiene entradas `key`.
