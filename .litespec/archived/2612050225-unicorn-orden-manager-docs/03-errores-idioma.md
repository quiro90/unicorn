# 03 · Errores en el idioma elegido

**Resultado:** un error que llega a la ventana sale en el idioma de la operación. Hoy se mezclan errores solo en español ("cliente desconocido", "no se pudo…"), traducidos con `lang.text` y uno en inglés (`memory.go`, "relations_mb must be between"). Es el único cambio visible del spec: cambia el texto, no cuándo hay error.

## Tareas

- [x] Errores de validación y de operación que devuelven los métodos de `ManagerService` o los pasos de `install`/`uninstall` con `ui.Lang().text(es, en)` o `lang.text`: `newPlan` (cliente y perfil desconocido), `resolveProviders` (proveedor desconocido), `installBinary`, `copySelf`, `openPayloadBinary`, `readSkill`, `installSkills`, `removeHookEntries`, `deleteKey`, `createShortcut`, `removeShortcutFile`, `addToUserPath`, `SetPath`, `uninstall`, `removeSkill`, `writeMemoryBudget` (recibe el idioma; `SetMemoryBudget` usa `initialLanguage`).
- [x] Los errores internos que solo envuelven otro (`%w` sin texto para la persona) no se tocan. No pasar `lang` a funciones de bajo nivel solo por esto: traducir en el paso que ya tiene `ui`.
- [x] Tests: uno de tabla que, con `english`, el error de cliente desconocido y el de tope de memoria fuera de rango salen en inglés; los tests actuales que comparan texto en español siguen pasando con `spanish`.

## Aceptación

- Verificación Go del spec en verde.
- `Apply` con `Language: "en"` y un cliente inexistente devuelve un error en inglés; con `"es"`, en español.
- `rg -n 'fmt.Errorf\("no se|errors.New\("no se' installer/*.go` (sin tests) no devuelve nada que llegue a la ventana sin pasar por `text`.

## Evidencia (2026-12-05)

- `TestErrorsFollowTheLanguage` (`service_test.go`, nuevo): `Apply` con `"en"` y un cliente inexistente → `unknown client "Nadie"`; con `"es"` → `cliente desconocido "Nadie"`; `writeMemoryBudget` fuera de rango en los dos idiomas.
- `gofmt`, `go vet` y `go test ./...` en verde. Único cambio en tests existentes: `installBinary(…, spanish)` (firma nueva).
- Desvío del plan, a propósito: las funciones que arman el mensaje y se llaman desde dos lugares (`removeSkill`, `removeHookEntries`, `deleteKey`, `removeShortcutFile`, `editJSONFile`, `readSkill`, `openPayloadBinary`, `installBinary`, `copySelf`, `writeMemoryBudget`) reciben `lang language`; las que ya tenían `ui` usan `ui.Lang().text`.
- Quedan en español a propósito: `defaultEnvironment` (antes de abrir la ventana; `log.Fatal`), `loadCatalog` (catálogo embebido), `readTOML` ("configuración inválida", error interno que envuelven otros) y el detalle de `errUnmergeable` (`json_edit.go`), que aparece dentro del aviso traducido de `installHooks`.

Docs: instalador — los errores que devuelve `ManagerService` salen en el idioma de la operación (`lang.text`), salvo los internos de `readTOML` y `json_edit.go`.
