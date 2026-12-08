# 01 · Aplicar la selección sin reinstalar

**Resultado.** **Aplicar cambios** en el administrador solo escribe lo que la persona eligió. Un componente ajeno (binario en uso, modelo ausente sin red, acceso directo) ya no puede hacer fallar el guardado de una clave o de un agente.

**Punto de partida.** `ManagerService.Apply` ([service.go:40](../../../installer/service.go)) llama siempre a `install()` ([install.go:12](../../../installer/install.go)): `installPrograms` (versión, `stopEngine`, copia de `unicorn` y del Manager) y `configureInstall` (`unicorn.toml`, PATH, acceso directo, `env.models` con sha256 de ~318 MB, claves, `apis.toml`, skills, hooks, `pruneDeselected`). `configureInstall` recibe `applyProviders bool` solo para que `Update` se salte claves y `apis.toml`.

| Operación | Qué ejecuta |
|---|---|
| Instalar (asistente) | programas + base + selección |
| Reaplicar instalación | programas + base + selección (lo aplicado) |
| Actualizar / Reinstalar | programas + validar configs + base + skills/hooks de lo aplicado (claves y `apis.toml` quedan) |
| **Aplicar cambios** (administrador) | **solo selección** |

**Tareas**

- [x] En `install.go`, partir `configureInstall` en:
  - `installBase(plan, env, ui)`: `unicorn.toml`, PATH, acceso directo, modelos Blink;
  - `applySelection(plan, env, ui)`: claves, `apis.toml`, skills, hooks, `pruneDeselected`.
  `install()` = `installPrograms` + `installBase` + `applySelection`. Borrar `applyProviders`.
- [x] `Update` = `installPrograms` + `resetIncompatible` + `installBase` + `applySelection` con lo aplicado, leído **después** de `resetIncompatible` (`appliedRequest(currentState(env))`: proveedores configurados con su modelo y URL vigentes y sin clave nueva). Así no hace falta un modo especial: una clave vacía se conserva y, con el paso 02, nada se borra sin `Remove`; `apis.toml` se reescribe igual a como lo leyó el CLI nuevo. Hasta que esté el paso 02, mantener el comportamiento actual de `Update` sobre claves (no borrar).
- [x] Separar en el servicio: `Install(req)` (asistente) y `Apply(req)` (administrador; exige instalación completa y llama solo a `applySelection`). `Reapply` llama a `Install` con lo aplicado. Regenerar bindings y actualizar `Wizard.svelte` (usa `Install`) y `lib/actions.ts`.
- [x] `SetLanguage` sigue escribiendo solo `unicorn.toml`; comprobar que el idioma del borrador no depende de Apply.
- [x] Texto de **Reaplicar instalación** ([Settings.svelte:51](../../../installer/frontend/src/views/Settings.svelte)): aclarar que es la reparación completa (detiene el motor, recopia binarios, revisa modelos).
- [x] Docs: `instalador.md` §Flujo punto 2 y tabla de métodos.

**Comprobaciones.** Test Go con entorno inyectado que cuente llamadas: `Apply` del administrador no llama a `stopEngine` ni a `models`, no reescribe el binario (mtime/contenido) y sí escribe skill, hook y clave; con `env.models` fallando, `Apply` termina bien. Los tests actuales de `Reapply`, `Update` (`TestReplacementValidatesWithIncomingCLIAndKeepsKeys`, `TestForeignManagerOnlyUpdatesAndCopiesBothBinaries`) y de desmarcado siguen pasando.
