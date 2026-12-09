# 03 Go: escritura de archivos y validación de TOML

Estado: done · Requiere: —

## Resultado

Escribir un archivo, un JSON o un TOML validado por `unicorn` se hace en un solo lugar. Los archivos en disco quedan byte a byte iguales que hoy: JSON con sangría de dos espacios y salto de línea final, permisos `0o644` o los que ya tenía el archivo, y respaldo `.bak-unicorn`.

## Hallazgos (base `fcba23f`)

- **`fsutil.go`:** `writeFile(path, data)` crea la carpeta y escribe atómico, siempre con `0o644`. Lo vuelven a implementar a mano:
  - `skill.go` `writeSkill` (90-101): `MkdirAll` + `writeAtomic` 0o644;
  - `hooks.go` `editConfigFile` (324-357): `MkdirAll` + `writeAtomic` con el permiso del archivo previo.
- **«Serializar a JSON con sangría + `\n` + escritura atómica»** se repite en `registry.go` `saveRegistry` (70-79), `models.go` (284-291, `manifest.json`) y `sessions.go` `writeSessionsSetup` (503-509).
- **`removeIfExists`** está en `schedule.go:239`. Se escribe a mano (`os.Remove` + `fs.ErrNotExist`) en `apis.go:91`, `apis.go:115` y `hooks.go:306`.
- **Validación de TOML idéntica** en `apis.go` `saveApis` (112-133) y `advanced.go` `changeAdvanced` (93-123): `toml.Marshal`, escribir `<ruta>.check`, `defer os.Remove`, `env.memory.run(home, cmd, "--check", candidate)`, recortar `error:` con la misma expresión y `os.Rename`. Además, `changeAdvanced` relee y serializa igual que `updateUnicornConfig` (`unicorn_toml.go:64-76`).
- **`env.memory` / `memoryRunner`** (`environment.go:33`, `memory.go:141`) corre cualquier comando de `unicorn`: `memory …`, `settings`, `apis`, `--check`, `sessions-calibrate`. Por eso `memoryJSON` solo sirve para `memory …`, y `AdvancedSettings` (`advanced.go:34`), `readApis` (`apis.go:40`) y `runningMemory` (`uninstall.go:152`) decodifican la salida a mano.
- **`"SKILL.md"` escrito a mano** en `skill.go:95`, `uninstall.go:87` y `uninstall.go:221`, aunque existe la constante `skillFileName` (`skill.go:13`).

## Decisiones

- `writeFile(path string, data []byte, perm os.FileMode)`: todos los que escriben pasan el permiso, y se acaban los `MkdirAll` + `writeAtomic` sueltos. `binary.go` sigue con `writeAtomic` porque copia desde un `io.Reader`.
- `writeJSON(path string, v any) error` (nuevo, en `fsutil.go`): `MarshalIndent` con dos espacios, `\n` final, `0o644`.
- `editConfigFile` pasa a `fsutil.go` con el nombre `rewriteWithBackup`. Es una utilidad de archivos (leer, editar, respaldar, escribir) y no algo propio de los hooks. Los mensajes siguen bilingües.
- `removeIfExists` pasa a `fsutil.go`.
- `writeChecked(env, path, command string, cfg map[string]any) error` (nuevo, en `unicorn_toml.go`): serializa, escribe `.check`, valida con `unicorn <command> --check`, recorta `error:` y renombra.
  - `saveApis` conserva lo propio: sin secciones, borra el archivo.
  - `changeAdvanced` queda en «catálogo → `readTOML` → `change` → `writeChecked`».
  - `updateUnicornConfig` no valida (lo usan el idioma y `[sessions]`, que escribe Go mismo) y queda igual.
- **Renombrar `memoryRunner` → `cliRunner` y `env.memory` → `env.cli`.** El comentario pasa a decir que es el binario `unicorn` (cualquier subcomando). Se agrega `cliJSON(env, out any, args ...string) error` (sin el prefijo `memory`), y `memoryJSON` queda como `cliJSON(…, "memory", …)` o se reemplaza en sus usos si así se lee igual de bien. `AdvancedSettings`, `readApis` y `runningMemory` lo usan.
- En `skill.go` y `uninstall.go`, `skillFileName` en lugar del literal. Los tests pueden seguir con el literal, porque describen el resultado esperado.

## Tareas

- [x] **`fsutil.go`:** `writeFile` con `perm`, `writeJSON`, `removeIfExists` (movido) y `rewriteWithBackup` (movido desde `hooks.go`). Actualizar todas las llamadas (`grep -n "writeFile(\|writeAtomic(\|ErrNotExist" *.go`).
- [x] **`registry.go`, `models.go` y `sessions.go`:** usar `writeJSON`.
- [x] **`skill.go`:** `writeSkill` con `writeFile`.
- [x] **`unicorn_toml.go`:** `writeChecked`. `apis.go` `saveApis` y `advanced.go` `changeAdvanced` lo usan. Borrar los imports que queden sin uso.
- [x] **`environment.go`, `memory.go` y los usuarios:** renombrar a `cli`/`cliRunner`, con `cliJSON`. Los tests (`helpers_test.go` y los que construyen `memoryRunner`) se ajustan.
- [x] **`skillFileName`** en `skill.go` y `uninstall.go`.

## Aceptación

- Requerido: `gofmt -l .` vacío, `go vet ./...` y `go test ./...` ok. Los tests que ya existen cubren:
  - el `.check` que se borra y el error recortado (`advanced_test.go:77-89`, `apis_test.go:86`);
  - el respaldo y el permiso de los hooks (`hooks_test.go`);
  - el registro y la skill.
- Requerido: `grep -n 'MarshalIndent' *.go` (sin `_test`) solo en `fsutil.go`. `grep -n 'os.MkdirAll(filepath.Dir' *.go` solo en `fsutil.go`. Sin `"SKILL.md"` en el código de producción.
- Test nuevo: `writeChecked` con un `cliRunner` falso que falla con `error: bad value`. El error devuelto es `bad value`, el original queda intacto y no queda `.check`. Si `advanced_test` ya lo cubre por `changeAdvanced`, alcanza con que siga pasando.

## Resultado de checks

- `gofmt -l .` vacío, `go vet ./...` ok, `go test ./...` ok (2026-12-09).
- `MarshalIndent` en producción solo en `fsutil.go`; sin `"SKILL.md"` literal fuera de `skillFileName`.
- `os.MkdirAll(filepath.Dir…)` queda fuera de `fsutil.go` en tres casos a propósito:
  - `path.go`: el rc del shell se escribe con `os.WriteFile`, porque un rename atómico rompería un rc que es un enlace, como hacen los gestores de dotfiles;
  - `shortcut.go`: cada sistema escribe el acceso a su manera;
  - `llama.go`: la extracción escribe desde un `io.Reader` y crea enlaces.
- El test de `writeChecked` ya existía: `TestSetAdvancedDoesNotWriteWhatRustRejects` cubre el error sin `error:`, el archivo intacto y que no quede `.check`. `apis_test` cubre el camino de `apis`.
- **Decisión:** `memoryJSON` queda como método de una línea sobre `cliJSON`, porque lo usan 15 llamadas de `memory.go` y `sessions.go` con el prefijo `memory`.

Docs: instalador. `fsutil.go` concentra la escritura: `writeFile` con permiso, `writeJSON`, `removeIfExists` y `rewriteWithBackup`, que respalda en `.bak-unicorn`. `writeChecked` (`unicorn_toml.go`) valida `apis.toml` y `unicorn.toml` con `unicorn <cmd> --check` antes de reemplazarlos. `env.cli` corre cualquier subcomando de `unicorn`, y `cliJSON` decodifica su salida.
