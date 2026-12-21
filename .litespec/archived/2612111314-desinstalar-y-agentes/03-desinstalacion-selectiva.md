# 03. Desinstalación selectiva

Resultado: el diálogo "¿Desinstalar Unicorn?" muestra lo que siempre se quita y cinco casillas para conservar (Métricas, Claves API, Memoria, Modelos, Configuración), todas desmarcadas. Desinstalar borra lo siempre quitado más lo no marcado y deja lo marcado intacto en `~/.unicorn`.

Prerrequisitos: 01 (quitar hooks deja los archivos limpios y sin `.bak-unicorn`) y 02 (el acceso directo se registra igual que hoy; la desinstalación borra cualquiera de los dos que exista).

## Decisiones locales

- **API:** `ManagerService.Uninstall(keep UninstallKeep)` con `UninstallKeep{Stats, Keys, Memory, Models, Config bool}` (nuevo). `uninstall(env, ui, keep)`.
- **Clasificación única:** una función (reemplaza a `dataGroup`) devuelve, para cada ruta relativa a `<home>`, su grupo según la tabla del spec: `stats`, `keys` (sin rutas), `memory`, `models`, `config` o `always`. La usan la vista previa (tamaños) y el borrado: lo que se muestra es lo que se borra.
- **Vista previa:** `UninstallPreview.Data` pasa a ser por casilla (`stats`, `memory`, `models`, `config`) con bytes, más el tamaño de lo que siempre se borra. `Keys` y `KeysError` siguen igual y alimentan la casilla Claves API. `Items`, `Path`, `Schedule` y `Running` se muestran como "Siempre se quita".
- **Orden del borrado** (avisa y sigue ante fallos, como hoy):
  1. skills, hooks y accesos (`detect`);
  2. claves, solo si `!keep.Keys`;
  3. PATH;
  4. tarea programada;
  5. terminar los procesos de memoria (`runningMemory`) y el daemon (`stopEngine`), siempre, porque bloquean el borrado de `bin/` en Windows;
  6. borrar `<home>`.
- **Borrado de `<home>`:**
  - sin nada conservado, `os.RemoveAll(<home>)` como hoy;
  - con algo conservado, recorrer `<home>` y borrar cada archivo de grupo no conservado o `always`, después las carpetas que quedaron vacías, y dejar `<home>` si queda algo.
  - `bin/` se borra al final. Si el Manager que corre está adentro, `removeAfterExit` recibe `bin/` (no `<home>`) cuando hay algo conservado, y `<home>` cuando no.
  - `installations.json` se borra siempre: sin él, la próxima apertura no ve una instalación ni una instalación a medias (`installationStarted` mira `bin/unicorn` y el registro).
- **Mensaje final:** "Unicorn se desinstaló. Se conservó: …" con lo marcado y la ruta `<home>`; sin nada marcado, el texto actual.
- La memoria de sesiones activa con su tarea programada: la tarea se quita siempre. Si se conserva la configuración, `[sessions] enabled` queda como estaba y el paso 04 decide al reinstalar.

## Tareas

- [x] `installer/uninstall.go`: `UninstallKeep`, clasificación, vista previa por casilla, borrado selectivo, `removeHome` con conservación, mensaje final. `installer/service.go::Uninstall(keep)`. `selfremove_*.go` sin cambios de firma (reciben la carpeta).
- [x] `installer/frontend/src/views/Settings.svelte`, modal:
  - bloque "Siempre se quita": programas en `<home>/bin`, PATH, tarea, accesos, integraciones (la lista actual de `items`) y procesos;
  - bloque "Conservar en `<home>`" con cinco casillas desmarcadas, cada una con su tamaño (Claves API con la lista de ids o el error del almacén) y una línea que diga qué incluye;
  - botón "Desinstalar". Mientras carga la vista previa sigue deshabilitado, como hoy;
  - textos es/en; bindings de Wails regenerados.
- [x] Tests (`uninstall_test.go`, con `UNICORN_HOME` temporal, `keyring.MockInit()` y perfiles falsos):
  - sin casillas, `<home>` no existe y no quedan claves, skills, hooks, PATH ni tarea;
  - solo Memoria: quedan `memory/relations.db` y `memory/sessions.db`; no quedan `memory/sessions-setup.json`, `memory/llama-server.log`, `bin/`, `installations.json` ni `tmp/`;
  - solo Configuración: quedan `unicorn.toml`, `apis.toml`, `memory/sessions-setup.json` y `memory/calibrate/`;
  - solo Claves: el almacén conserva las claves y `<home>` no existe;
  - Modelos: quedan `models/` y `llama/`;
  - Métricas: quedan `stats.json` y `stats.lock`;
  - una ruta desconocida (`foo.txt`) se borra siempre;
  - la vista previa suma los mismos bytes que el borrado deja o quita.
- [x] Docs: `.litespec/docs/instalador.md` ("Registro y desinstalación", flujo paso 5) y `.litespec/docs/estado.md` (columna o nota de a qué casilla pertenece cada ruta).

## Aceptación y verificación

- Requerido: `go test ./...`, `gofmt`, `go vet`, `npm run check` y `npm run build`.
- Para la persona: desinstalar en Windows desde la copia instalada conservando Memoria y comprobar que `bin/` desaparece al cerrar y `memory/` queda.

## Resultado

Hecho. `UninstallKeep`, `dataGroup` con los grupos `stats/memory/models/config/always`, `homeData` y `walkHomeFiles` compartidos por la vista previa y el borrado, `removeHome(env, keep)` con `removeOrSchedule` (`<home>` o `bin/`) y `removeEmptyDirs`, `keptNames` para el mensaje final. Modal de Configuración con «Conservar» (5 casillas desmarcadas, tamaño o ids) y «Siempre se quita». Bindings regenerados con `wails3 generate bindings -ts -i`. Tests: `TestUninstallKeepsOnlyWhatIsChecked` (cada casilla y todas juntas, ruta desconocida, `bin/`, registro y `tmp/` borrados, sin parecer instalación), `TestUninstallCanKeepKeysOnly`, `TestPreviewMatchesWhatIsRemoved`; `TestUninstallPreviewListsWhatIsLost` pasó a los grupos nuevos. Pendiente de la persona: desinstalar desde la copia instalada en Windows conservando Memoria (autoborrado solo de `bin/`).

## Docs

`instalador.md` («Registro y desinstalación»: grupos, vista previa, desinstalar), `estado.md`, `README.md`.
