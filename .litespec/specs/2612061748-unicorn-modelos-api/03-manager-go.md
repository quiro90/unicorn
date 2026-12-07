# 03 · El Manager escribe `apis.toml`

Estado: done. Requiere: 02.

## Resultado

El estado de cada proveedor incluye su opción actual y su problema, si lo hay. Al aplicar, el Manager escribe `apis.toml` validado por Rust; restablecer borra una entrada o, con el archivo ilegible, el archivo entero.

## Cambios

- **Estado** (`installer/state.go`): `ProviderState` suma `Recommended`, `Alternative`, `Model`, `URL`, `Problem`; `State` suma `ApisError` (archivo ilegible). Se llenan con `unicorn apis` (mismo ejecutor que `AdvancedSettings`, `s.env.memory.run`). Si el comando falla, los campos quedan vacíos y el resto de la pantalla funciona.
- **Borrador:** cada proveedor guarda su elección: `recommended`, `alternative` o `custom` (`model`, `url`).
  - Recomendado → sin entrada en el archivo.
  - Alternativa → `model = <alternativa>`.
  - Personalizado → `model` y/o `url` escritos.
  - Quitar un proveedor borra también su entrada.
- **Aplicar:** después de guardar las keys, arma `apis.toml` desde el archivo actual (conserva entradas de proveedores que no se tocaron y secciones desconocidas), lo escribe en `apis.toml.check`, corre `unicorn apis --check` y recién entonces lo renombra. Error de Rust → se devuelve tal cual y el archivo no cambia. Sin entradas, el archivo se borra.
- **Restablecer** (`ResetApis(names []string) error`): sin nombres borra `apis.toml` entero (caso archivo ilegible); con nombres borra esas secciones. Inmediato, no pasa por el borrador.

## Decisiones locales

- Archivo nuevo `installer/apis.go` (+ `apis_test.go`); reusa `readTOML`/`writeFile` de `unicorn_toml.go`.
- Con el archivo ilegible, aplicar no lo pisa: avisa en el registro que se restablezca y sigue con el resto de la instalación (un error frenaría binario, skill y hooks).
- `unicorn_toml.go` no vuelve a mencionar `web.keys`/`web.models`.
- Bindings TS versionados: regenerarlos como en el spec de Avanzado (`wails3 generate bindings -d frontend/bindings -ts -i`).

## Tareas

- [x] Campos nuevos en el estado.
- [x] Elección por proveedor en el borrador y escritura validada al aplicar.
- [x] `ResetApis`.
- [x] Tests (`UNICORN_HOME` temporal, ejecutor falso como en `advanced_test.go`):
  - Recomendado no escribe nada; alternativa y personalizado escriben su entrada; volver a recomendado la borra.
  - Quitar el proveedor borra su entrada.
  - Se conservan entradas ajenas y secciones desconocidas.
  - `--check` con error no escribe.
  - Archivo ilegible: aplicar avisa y no lo toca; `ResetApis()` lo borra; `ResetApis([openai])` borra solo esa sección.

## Aceptación

`cd installer && gofmt -l . && go vet ./... && go test ./...`.
