# 03 · API del Manager para las opciones avanzadas

Estado: done. Requiere: 02 (`unicorn settings` y `--check`).

## Resultado

El frontend puede pedir el catálogo, guardar cambios y restablecer claves; cada guardado se valida con Rust antes de tocar el archivo.

## Métodos nuevos en `ManagerService`

- `AdvancedSettings() ([]Setting, error)`: corre `unicorn settings` con el mismo ejecutor que usa `memoryJSON` (`installer/memory.go:142`, `s.env.memory.run`) y decodifica.
- `SetAdvanced(values map[string]any) error`: aplica cada `sección.clave` sobre el mapa de `readTOML`, pasa el TOML resultante a `unicorn settings --check` y, solo si sale 0, lo escribe con `updateUnicornConfig` (`installer/unicorn_toml.go`). Error de Rust → se devuelve tal cual.
- `ResetAdvanced(keys []string) error`: borra esas claves (y la sección si queda vacía), valida y escribe. Sin claves = todas las del catálogo.

## Decisiones locales

- Solo se tocan claves que están en el catálogo; nunca `[ui]`, `[memory]`, `[sessions]` ni `web.keys`/`web.models`.
- Actualizar el comentario de cabecera de `unicorn_toml.go` (hoy dice que el Manager solo escribe idioma y `relations_mb`).
- Bindings TS versionados: regenerarlos (`installer/frontend/bindings/`).

## Tareas

- [x] Tipo `Setting` (campos del JSON del paso 02) y los tres métodos.
- [x] Tests (`advanced_test.go`, con `UNICORN_HOME` temporal y ejecutor falso como en `memory_test.go`): guardar conserva `[ui] language` y `[memory]`; `--check` con error no escribe; reset borra la clave y la sección vacía; una clave fuera del catálogo se rechaza.
- [x] Docs: `instalador.md` (qué escribe el Manager en `unicorn.toml`).

## Aceptación

`cd installer && gofmt -l . && go vet ./... && go test ./...`.

## Resultado de la aplicación

- `installer/advanced.go` y `advanced_test.go` (nuevos). Validación por archivo (`unicorn.toml.check` + `settings --check ARCHIVO` + rename), no stdin: el ejecutor (`memoryRunner.run`) no pasa stdin y así el archivo bueno se pone en su lugar de una vez. El prefijo `error:` de la CLI se quita del mensaje.
- Bindings regenerados con `wails3 generate bindings -d frontend/bindings -ts -i` (las `-i` mantienen el formato versionado: solo se suman los 3 métodos y `Setting`).
- Checks: `gofmt -l`, `go vet ./...` limpios; `go test -run "Advanced|MemoryBudget" ./...` ok.

Docs: instalador — Avanzado: catálogo de `unicorn settings`, escritura en `unicorn.toml.check` validada por Rust antes de reemplazar.
