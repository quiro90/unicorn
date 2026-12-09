# 05 Go: errores en el idioma de la ventana y desinstalación

Estado: done · Requiere: 04 (los mismos archivos)

## Resultado

Todo error que llega a la ventana sale en el idioma elegido. Desinstalar ya no anuncia «Quitado: …» cuando no pudo quitar algo.

## Hallazgos (base `fcba23f`)

- **Errores que llegan a la ventana solo en inglés**, mientras sus vecinos usan `text(es, en)`:
  - `sessions.go`: 173 y 293 (`interval must be one of`), 328 (`there is no calibration yet`), 336 (`%s does not exist`), 344 (`budget_mb must be between`), 435 (`unknown kind`).
  - `installed.go`: 60 (`there is no %q llama.cpp build`) y 76 (`was not installed by Unicorn`).
  - `advanced.go`: 51 y 75 (`unknown setting`) y `tomlValue` (132-156: `must be a whole number`, `must be a number`, `must be a list`, `must be a list of patterns`, `unknown kind`).
- **`uninstall.go:189`:** `ui.Info("Quitado: …")` se escribe después de `fail(...)`, aunque haya fallado.

## Decisiones

- Se usa `initialLanguage(s.env).text`, el patrón que ya se usa en `sessions.go`. Las funciones sin `s` reciben `lang language`, igual que `removeHookEntries`.
- `tomlValue` recibe `lang`.
- Los errores que son defensa contra un llamador del propio frontend (`unknown kind`, `unknown setting`) también se traducen: la regla es «todo lo que puede llegar a la ventana», sin excepciones que haya que recordar.
- **Desinstalación:** cada `remove…` devuelve `error`. Se informa «Quitado» solo si es `nil`, en el mismo `switch` o con un helper `removed(err, file)` que avisa o informa.

## Tareas

- [x] **Traducir** los errores listados. Pasar `lang` donde haga falta.
- [x] **`uninstall.go`:** informar «Quitado» solo cuando no hubo error.
- [x] **Tests:**
  - en `uninstall_test.go`, con una skill que no se puede borrar, el registro no dice «Quitado: <ruta>» y el error sí aparece;
  - en `sessions_test.go` o `advanced_test.go`, un error en español con idioma `es`, por ejemplo un intervalo inválido.

## Aceptación

- Requerido: `go test ./...` ok, con los dos tests nuevos.
- Requerido: `grep -nE 'fmt.Errorf\("|errors.New\("' sessions.go installed.go advanced.go apis.go memory.go` solo en errores internos que no llegan a la ventana. Cada uno que quede se justifica en este paso.

## Resultado de checks

- `gofmt -l .` vacío, `go vet ./...` ok, `go test ./...` ok (2026-12-09).
- `grep -nE 'fmt.Errorf\("|errors.New\("'` sobre `sessions.go`, `installed.go`, `advanced.go`, `apis.go` y `memory.go`: sin resultados. No quedan errores en un solo idioma.
- Tests nuevos:
  - `TestUninstallDoesNotReportFailedRemovalAsDone` (`uninstall_test.go`): con una skill registrada que no es la de unicorn, la desinstalación devuelve error, avisa «no es la skill de unicorn», no dice «Quitado: …» y no borra el archivo. Con el código anterior ese «Quitado» salía siempre.
  - `TestSessionsErrorsUseTheChosenLanguage` (`sessions_test.go`): el intervalo inválido sale en español con `es` y en inglés con `en`.

**Decisiones:**
- El mismo chequeo del intervalo en `SessionsEnable` y `SessionsSetInterval` pasa a ser un solo `checkInterval(minutes, lang)`.
- Las claves desconocidas de Avanzado comparten `unknownSetting(key, lang)`.
- `tomlValue` recibe `lang` y arma sus errores con un `invalid(es, en)` local.

Docs: none
