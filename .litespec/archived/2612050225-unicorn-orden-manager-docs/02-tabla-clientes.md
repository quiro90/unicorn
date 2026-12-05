# 02 · Tabla única de clientes

**Resultado:** todo lo que se sabe de un cliente (carpeta de skills, variable de configuración, hook, perfiles, aviso) está en una fila de `clients` (`clients.go`). Agregar o cambiar un cliente es tocar esa fila. Mismos archivos escritos que hoy.

Hoy está repartido: tabla `clients` (`clients.go:36`), mapa `hookSpecs` por nombre (`hooks.go:40`), `switch` por nombre en `userSkillRoots` (`clients.go:156`), `userHookFiles` (`hooks.go:76`) y `hookNote` (`hooks.go:220`), y los nombres `"Devin Local"` y `"Qoder CLI"` escritos a mano.

## Tareas

- [x] **Primero, el test de regresión** (nuevo, en `hooks_test.go` o `clients_test.go`): con un `environment` de prueba (home temporal, `getenv` con y sin `COPILOT_HOME`/`GEMINI_CLI_HOME`/`QWEN_HOME`/`APPDATA`, dos perfiles de Claude y dos de Codex), fija para **cada uno de los 14 clientes**: raíces de skill (`userSkillRoots`), archivos de hooks (`userHookFiles`), `hasHook`, `hookNote` en es y en, y `ClientState.Skill`. Debe pasar contra el código actual antes de tocar nada.
- [x] `Client` pasa a tener el hook (`Hook *hookSpec`, nil si no tiene), cómo resuelve sus carpetas (por ejemplo `profiles: profileClaude | profileCodex | none` y, para Devin, una función o campo para su config) y el aviso (`noteES`, `noteEN`). Se borra el mapa `hookSpecs`; `hasHook(c)` es `c.Hook != nil`.
- [x] `userSkillRoots`, `userHookFiles` y `hookNote` leen la fila, sin `switch` por nombre. Constantes para los nombres que el código todavía necesite.
- [x] Un solo `profilesUnder(prefix, envVar, marker)` reemplaza el cuerpo duplicado de `claudeProfiles` y `codexProfiles` (`clients.go:98-132`); `claudeJSON` queda como está.
- [x] `defaultClients` usa `clientDetected` (hoy repiten la lógica; `service.go:145`, `clients.go:64`).
- [x] `registry.go` (`stillInstalled`), `uninstall.go` (`detect`) y `hooks.go` (`removeHookEntries`) buscan el hook por cliente con `lookupClient(name)`; el registro sigue guardando el nombre (formato sin cambios).

## Aceptación

- El test nuevo pasa igual antes y después; verificación Go del spec en verde.
- `grep -n '"Devin Local"\|"Qoder CLI"' installer/*.go` (sin tests) solo aparece en la tabla.
- `installations.json` y los JSON de hooks que escriben los tests existentes son idénticos (los tests de `hooks_test.go`, `install_test.go` y `uninstall_test.go` no cambian).

## Evidencia (2026-12-05)

- `TestClientTargets` (`clients_test.go`, nuevo): 14 clientes, con y sin `COPILOT_HOME`/`GEMINI_CLI_HOME`/`QWEN_HOME`/`APPDATA`; pasó contra el código anterior y pasa después.
- `go vet` y `go test ./...` en verde. En `hooks_test.go` solo cambió el acceso: `hookSpecs[x]` → `*clientNamed(x).hook`, `hooks` → `hooksRoot`, `env.devinConfig()` → `env.appConfigPath("devin/config.json")`.
- Bindings regenerados sin diferencias (20 métodos, 19 modelos): `Client` no viaja a la ventana.
- `"Devin Local"` y `"Qoder CLI"` solo en la tabla.
- Nombres finales: `lookupClient(name)` (producción; `clientNamed` sigue siendo el helper de tests), `Client.hook`, `Client.profile` (`claudeProfile`/`codexProfile`), `Client.profileSkills`, `Client.note`, `hookSpec.profileFile`/`appConfig`/`userFile`, `profiles.of(kind)`, `profilesUnder`.

Docs: instalador — cada fila de `clients` (`clients.go`) tiene skill, variable de directorio, perfiles, hook (`hookSpec`: archivo por perfil, de aplicación o de usuario) y aviso; agregar un cliente es agregar una fila.
