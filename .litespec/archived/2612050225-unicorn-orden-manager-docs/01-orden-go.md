# 01 · Archivos con una responsabilidad y sin duplicaciones

**Resultado:** mismo comportamiento; cada archivo de `installer/` hace una cosa y cada regla está escrita una vez.

## Tareas

- [x] `service.go`: queda con `ManagerService`, sus métodos y `run`. Nuevo `state.go`: `State`, `ClientState`, `ProfileState`, `ProviderState`, el cuerpo de `State()` (como función `buildState(env)` o similar), `profileStates`. Nuevo `eventui.go`: `eventUI`, `LogEvent`, `ProgressEvent`, constantes de eventos (y la interfaz `UI` de `ui.go`, que se borra). Los tipos exportados no cambian de nombre ni de campos.
- [x] `plan.go`: recibe `ManagerService.plan` como `newPlan(req, env, lang)` y `knownProfiles`; `Plan.profiles()` y el tipo `profiles` pasan de `clients.go` a `plan.go`.
- [x] Nuevo `fsutil.go`: `writeAtomic`, `writeFile`, `fileExists` (desde `environment.go` y `config.go`) e `insideDir` (desde `service.go`); `removeHome` (`uninstall.go:153`) usa `insideDir` (ojo: hoy acepta `rel == "."`; conservar ese caso).
- [x] `unicorn_toml.go`: absorbe `readTOML` y se borra `config.go`. Nuevo `updateUnicornConfig(home, func(cfg map[string]any))`; `writeUnicornConfig` y `writeMemoryBudget` (`memory.go:156`, se mueve acá) lo usan. Quitar la rama muerta `lang == ""` de `writeUnicornConfig` (el `Plan` siempre trae idioma por `parseLanguage`).
- [x] Nuevo `unicornBin(home)` en `binary.go`; reemplaza `filepath.Join(binDir(home), binaryName())` en `binary.go`, `diagnostics.go`, `memory.go` (×2), `registry.go`.
- [x] Nuevo `model.bytes()` en `models.go` (método en vez de `modelBytes`); lo usan `State` y `diagnose`.
- [x] `path.go`: un `isUnicornLine(line, dir)` para `Add`, `Contains` y `Remove` de `rcPathManager`. No cambiar permisos ni la escritura (fuera de alcance).
- [x] Borrar `storedProviders` (`keys.go:36`, sin uso). `providersOf` se queda (lo usan los tests).
- [x] Renombrar las variables `any` (`service.go` `profileStates`, `hooks.go` `installHooks`) a `anySelected` / `hooked`.
- [x] `uninstall.go:130`: `errors.New` en vez de `fmt.Errorf("%s", …)`.
- [x] Comentarios: corregir el de `install` (`install.go:8`: la poda corre siempre; `Modify` solo agrega la línea "Actualizando…"), y quitar de `clients.go:32-35` las referencias a `../liteSpec/profiles.go`, `03-skill.md` y `06-perfiles-registro-desinstalar.md`.

## Aceptación

- Verificación Go del spec en verde, sin tocar las aserciones de los tests.
- `git diff installer/frontend/bindings` vacío (ningún tipo exportado cambió).
- `grep -n "binaryName())" installer/*.go` solo aparece en `unicornBin` y en `payload.go`/tests.

## Evidencia (2026-12-05)

- `gofmt -l .` sin salida, `go vet ./...` y `go test ./...` en verde (64 `Test*`, aserciones sin cambios).
- `wails3 generate bindings -clean -ts -i -d frontend/bindings`: 20 métodos, 19 modelos, `git diff frontend/bindings` vacío.
- `binaryName())` solo en `unicornBin` y `payload.go`.
- `removeHome` usa `insideDir`: el caso `rel == "."` (self igual a `home`) no puede darse porque `self` es un ejecutable, no la carpeta.
- Adelantado del paso 02: `defaultClients(env)` usa `clientDetected` (estaba en `state.go`).
- `State()` es `currentState(env)` en `state.go`; `plan` es `newPlan(req, env, lang)`; `section(cfg, name)` crea la tabla TOML que falte.

Docs: instalador — `service.go` solo tiene los métodos de `ManagerService`; `state.go`, `eventui.go`, `plan.go` (`newPlan`), `fsutil.go` y `unicorn_toml.go` (`updateUnicornConfig`, también `[memory] relations_mb`).
