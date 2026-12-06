# 01 · Servicio: inventario y gestión de `llama-server` y Gemma

## Resultado

El servicio Go expone lo necesario para que las vistas muestren y gestionen el motor:

- qué `llama-server` hay y cuál está en uso;
- con qué aceleración y de dónde viene cada uno;
- bajar una build del catálogo, borrar una propia y borrar Gemma.

Todo borrado que afecte a la memoria la desactiva primero. Lo guardado se conserva.

## Base existente

- `findServers` y `LlamaServer{Path, Build, Old, Own}`: `installer/llama.go:98-139`.
- `llamaCatalog.pick`: `llama.go:82`. Elige la build recomendada.
- `installBuild`: `llama.go:152`. Descarga, verifica y extrae en `<home>/llama/<accel>`.
- `SessionsStatus`, `SessionsPlan`, `SessionsSetServer` y `disableSessions` están en `installer/sessions.go`.
- `sessionsModel`: `installer/diagnostics.go:84`.

## Decisiones

- **Aceleración:**
  - en las builds propias, sale del nombre de la carpeta (`vulkan`, `cpu`, `metal`);
  - en las externas, es `""` y la vista muestra «desconocida». No se lanza el servidor para averiguarla.
- **Origen:** `unicorn`, `path`, `winget` o `homebrew`. Sale del candidato que lo encontró en `findServers`.
- **Builds para descargar:** son las del catálogo para este SO y arquitectura (todas sus aceleraciones), marcadas como `recommended` (la que da `pick`) e `installed`.
- **`LlamaRemove`:**
  - rechaza rutas fuera de `llamaDir(home)`;
  - borra la carpeta `<home>/llama/<accel>` entera;
  - si esa carpeta contiene el `server` en uso, primero corre `disableSessions`.
- **`SessionsRemoveModel`:** corre `disableSessions` y después borra `catalog.Model.dir(home)`. No hay función para bajar Gemma suelta: la descarga ocurre al activar (`SessionsEnable`).
- **Cambiar de servidor:** se reutiliza `SessionsSetServer`; calibrar sigue siendo `SessionsRecalibrate`. No hace falta una función nueva.

## Tareas

- [x] `LlamaServer` suma `Accel string` y `Origin string`, y `findServers` los completa.
- [x] `SessionsStatus` suma `Engine *LlamaServer`: el servidor de `[sessions] server` con build, aceleración y origen; `nil` si no hay ninguno configurado.
- [x] Nuevo `LlamaInventory{Servers []LlamaServer; InUse string; Builds []LlamaBuildOption{Tag, Name, Accel, Size, Recommended, Installed}}` y `ManagerService.LlamaList()`.
- [x] Nuevo `ManagerService.LlamaDownload(accel string)`: reutiliza `installBuild` y rechaza una aceleración que no esté en el catálogo de este sistema.
- [x] Nuevo `ManagerService.LlamaRemove(path string)`, con las reglas de arriba.
- [x] Nuevo `ManagerService.SessionsRemoveModel()`.
- [x] Regenerar los bindings TS (`installer/frontend/bindings/…`), que están versionados.
- [x] Docs: [instalador.md](../../docs/instalador.md) › Memoria de sesiones. Agregar el inventario, las reglas de borrado (solo lo propio; si está en uso, desactiva) y el origen y la aceleración.

## Aceptación y verificación

Tests en `installer/sessions_test.go` o `llama_test.go`, con `environment` inyectado y `UNICORN_HOME` temporal, sin red real:

- Con `<home>/llama/vulkan/llama-server` y otro en el PATH: `LlamaList` devuelve los dos, con `Accel` `vulkan`/`""`, `Origin` `unicorn`/`path`, y `InUse` igual a `[sessions] server`.
- `LlamaRemove` sobre la ruta del PATH da error y no borra nada.
- `LlamaRemove` sobre la build propia en uso deja `enabled = false`, quita la tarea (planificador falso) y borra la carpeta. `sessions.db` sigue existiendo.
- `SessionsRemoveModel` desactiva y borra la carpeta del modelo.
- `LlamaDownload("cpu")` contra un servidor en 127.0.0.1 con el zip y el sha256 correctos deja `<home>/llama/cpu/llama-server`. Con `"cuda"` da error.

Comando requerido: `cd installer && gofmt -l . && go vet ./... && go test ./...`.

## Resultado de la aplicación (2026-12-05)

- Hecho en `installer/installed.go` (nuevo: `LlamaList`, `LlamaDownload`, `LlamaRemove`, `SessionsRemoveModel`, `forgetSessionsKey`, `serverInfo`, `ownBuildDir`) y en `llama.go` (`LlamaServer.Accel` y `.Origin`, `describeServer`, `buildsFor`, `cachedBuild`). En `sessions.go` se sumó `SessionsStatus.Engine`.
- Decisiones locales:
  - al borrar lo que está en uso, además de desactivar se quita `server` o `model` de `[sessions]`, para que no aparezca como faltante;
  - `cachedBuild` recuerda la build por ruta, fecha y tamaño, porque el estado se pide cada 3 s durante una corrida;
  - se reutiliza `samePath(a, b, foldCase)` de `path.go`.
- Checks: `gofmt -l .` vacío, `go vet ./...` ok y `go test ./...` ok (`installed_test.go`: 6 tests nuevos con servidor en 127.0.0.1). Bindings regenerados con `wails3 generate bindings -clean -ts -i -d frontend/bindings`.

Docs: instalador. Instalados › Programas lista `llama-server` con `accel` (carpeta propia o vacío) y `origin`. `LlamaRemove` solo borra `<home>/llama/<accel>/` y, si está en uso, desactiva y quita `server`. `SessionsRemoveModel` desactiva, quita `model` y borra la carpeta del modelo.
