# 01 · Borrar terminal y flags

Estado: done · Requiere: 00

## Resultado

No queda nada del instalador de terminal: ni asistente, ni flags, ni salida de texto. La lógica de instalación queda lista para que la GUI le pase un `Plan` armado en el frontend.

## Decisiones y restricciones

- Se borran: `wizard.go`, `terminal.go`, `consoleUI` (`ui.go` queda solo con la interfaz `UI`), `options.go` y `options_test.go` enteros, `usageError`, `run()` de terminal en `main.go`, las variables `UNICORN_KEY_*` como entrada del instalador (la clave llega desde la GUI) y la dependencia `charmbracelet/*` y `muesli/termenv` (`go mod tidy`).
- Se conserva: `Plan`, `install()`, `pruneDeselected`, `uninstall()`, `detect()`, `installedBefore`, `registeredClients`, `defaultClients`, perfiles, claves, hooks, modelos, registro, `selfremove_*`.
- `language` y `text(es, en)` se mudan a `lang.go` (nuevo); el idioma inicial sale de `[ui] language` de `unicorn.toml` o, si no hay, del sistema (español si empieza con `es`, si no inglés).
- `uninstall()` deja de preguntar (la GUI confirma antes) y pierde el parámetro `yes`.
- Lo que hoy hace `askProviders` sin preguntas (conservar la clave guardada, reutilizar la de la otra etapa de la misma cuenta, borrar las de proveedores desmarcados) pasa a una función sin E/S (`resolveProviders`, nueva) que usa el servicio del paso 02.

## Tareas

- [x] `resolveProviders` + tests (conservar, reutilizar Brave/Perplexity entre etapas, quitar).
- [x] Borrar lo listado; `go mod tidy`.
- [x] Ajustar `helpers_test.go` y los tests de `install`/`uninstall` a la nueva firma.

## Aceptación

- Requerido: `go test ./...` pasa.
- Requerido: `rg "charmbracelet|huh\.|--yes|usageError" installer/` no devuelve nada en código Go.

## Verificación

- Borrados `wizard.go`, `terminal.go`, `options.go`, `options_test.go`, `consoleUI`, `Confirm` de `UI` y la confirmación de descarga de modelos; `charmbracelet/*` fuera de `go.mod`.
- `resolveProviders` con test (`TestResolveProvidersOrderAndReuse`); `uninstall(env, ui)` sin preguntar; `language` en `lang.go` con idioma del sistema (`TestInitialLanguage`).
- `go test ./...` ok; `rg "charmbracelet|--yes|usageError" installer/*.go` sin resultados.

Docs: instalador.md — sin modo terminal ni flags; claves resueltas por `resolveProviders` (nueva, guardada o reutilizada de la misma cuenta).

## Continuación

Hecho.
