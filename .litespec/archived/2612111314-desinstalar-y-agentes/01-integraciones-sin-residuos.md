# 01. Integraciones sin residuos

Resultado: activar, desactivar (agente o perfil) y desinstalar dejan las carpetas de los agentes limpias. No hay `.bak-unicorn`, archivos de hooks vacíos ni skills o hooks de Unicorn en perfiles desmarcados, estén o no en el registro.

## Decisiones locales

- **Sin respaldo:** `fsutil.go::rewriteWithBackup` pasa a ser una reescritura simple (nombre nuevo, por ejemplo `rewriteFile`). Conserva todo lo demás: edición mínima por posición, permisos originales, escritura atómica (`writeFile`) y "sin cambios no escribe". La red de seguridad real ya existe: la fusión solo toca el bloque de Unicorn, rechaza JSONC o formas inesperadas (`errUnmergeable`) y la escritura es atómica.
- **Archivo vacío se borra:** si después de `removeHooks` el documento JSON no tiene otra cosa que un objeto `hooks` vacío (o queda `{}`), se borra el archivo. No hace falta saber si Unicorn lo creó: un archivo así no configura nada. Cualquier otra clave del usuario lo conserva. `ownsFile` (extensión de Pi) ya borra el archivo y no cambia.
- **Desactivar escanea, no solo el registro:** `pruneDeselected` usa el mismo escaneo que `uninstall.go::detect` (registro más todos los perfiles de todos los clientes con `env.allProfiles()`). Quita toda skill `unicorn/SKILL.md` y todo archivo con hooks de Unicorn que esta aplicación no volvió a escribir (lista `kept`). Una carpeta de skills compartida sigue mientras un cliente elegido la escriba (`kept`).
- El registro queda coherente: después de quitar, las entradas de archivos quitados no quedan (hoy `forgetClientsExcept` solo filtra por cliente). Las de perfiles desmarcados de un cliente que sigue elegido también se van.

## Tareas

- [x] `installer/fsutil.go`: reemplazar `rewriteWithBackup` por la reescritura sin respaldo y actualizar quienes la llaman (`hooks.go::installHooks`, `hooks.go::removeHookEntries`). Borrar el texto de error "no se pudo crear el respaldo" y todo comentario sobre `.bak-unicorn`.
- [x] `installer/hooks.go::removeHookEntries`: después de quitar los grupos, borrar el archivo si queda vacío según la regla de arriba (función nueva, por ejemplo `emptyHookDocument`).
- [x] `installer/install.go::pruneDeselected`: recorrer el resultado de `detect(env)` en lugar de `readRegistry`. Reutilizar `removeSkill` y `removeHookEntries` y luego limpiar el registro (las entradas cuyo archivo ya no está, más `forgetClientsExcept`).
- [x] Tests (`hooks_test.go`, `install_test.go`, `uninstall_test.go`):
  - instalar dos veces sobre un `settings.json` existente no deja `settings.json.bak-unicorn`;
  - quitar hooks de un archivo que solo tenía los de Unicorn lo borra;
  - con otra clave (`{"model": "x", "hooks": {...}}`) queda `{"model": "x", "hooks": {}}` o equivalente;
  - un perfil desmarcado de Claude Code con skill y hook escritos **fuera del registro** queda limpio tras `Apply`;
  - desmarcar un cliente que comparte la carpeta de skills con uno elegido conserva la skill;
  - el registro no conserva entradas de archivos quitados.
- [x] Docs: `.litespec/docs/instalador.md` (fusión de hooks sin respaldo, archivo vacío se borra, desactivar escanea perfiles) y quitar las menciones a `.bak-unicorn` en `.litespec/docs/`.

## Aceptación y verificación

- Requerido: `go test ./...` con los casos de arriba, `gofmt -l .` y `go vet ./...` en `installer/`.
- Búsqueda final: `rg -n "bak-unicorn|rewriteWithBackup" installer .litespec/docs` sin resultados.

## Resultado

Hecho. `rewriteFile` reemplaza a `rewriteWithBackup`; `removeHookEntries` borra el archivo si `emptyHookDocument`; `pruneDeselected` recorre `detect` y respeta `chosenFiles` (destinos del plan) además de lo escrito, para no tocar un archivo que quedó como paso manual; `forgetClientsExcept` también suelta entradas sin unicorn. Tests nuevos: `TestRemoveHookEntriesDeletesEmptyFile`, `TestEmptyHookDocument`, `TestApplyRemovesUnregisteredLeftovers`, `TestSharedSkillFolderStaysForAChosenClient`; ajustados `TestHooksKeepOtherHooksAndSettingsByteForByte`, `TestHooksJSONCIsNotTouched` y `TestUninstallRemovesOnlyUnicorn` (un `settings.json` que solo tenía hooks de unicorn ahora se borra). `rg "bak-unicorn|rewriteWithBackup"` en código y docs: solo la aserción de que no existe en `hooks_test.go`.

## Docs

`hook.md`, `instalador.md` (fusión mínima, flujo paso 6), `estado.md`, `README.md`: hooks sin respaldo; archivo que queda con `hooks` vacío se borra; desactivar escanea todos los perfiles.
