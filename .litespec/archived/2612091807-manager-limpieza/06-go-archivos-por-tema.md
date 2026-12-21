# 06 Go: responsabilidades por archivo

Estado: done · Requiere: 05 (los mismos archivos)

## Resultado

Cada archivo `.go` trata un solo tema y su nombre lo dice. El servicio (`service.go`) queda delgado: arma la UI y delega. Mover código no cambia el comportamiento.

## Hallazgos (base `fcba23f`)

- **`service.go` `Update`** (78-112) rehace a mano la secuencia de instalación: `refuseDowngrade`, `ensureLayout`, `installPrograms`, `resetIncompatible`, `newPlan(appliedRequest…)`, `installBase`, `installIntegrations` y `finishInstall`. `Install` y `Apply`, en cambio, delegan en `install.go`.
- **`llama.go` (~450 líneas) mezcla dos temas:**
  - el catálogo, la detección y la instalación de `llama-server`;
  - la extracción genérica de comprimidos: `extract`, `archiveEntry`, `readArchive`, `readZip`, `readTarGz`, `writeEntry`, `unsafeName` y `commonRoot` (231-394).
- **`sessions.go` (~560 líneas) mezcla:**
  - los tipos que ve la ventana;
  - la activación y la calibración (`SessionsEnable` … `SessionsCancel`);
  - la navegación y edición de temas (372-475: `SessionsList`, `SessionsTopic`, `SessionsForget`, `SessionsRenameTopic`, `SessionsEditNote`, `sessionsEdit`, `SessionsExclude` y sus tipos);
  - la persistencia (478-533: `validInterval`, `sessionsSetup*`, `writeSessions`, `readSessionsConfig`);
  - helpers genéricos al final (`boolRank`, `deref`, `derefString`).
- **`clients.go`** tiene el catálogo de clientes y, además, el descubrimiento de perfiles (180-260: `claudeProfiles`, `codexProfiles`, `profilesUnder`, `minimaxProfiles`, `allProfiles`, `profilesOf`, `profiles.of`). El tipo `profiles` está en `plan.go:34`.
- **`installed.go`** es el inventario de `llama-server` (`LlamaList`, `LlamaDownload`, `LlamaRemove`, `ownBuildDir`, `serverInfo`), más `SessionsRemoveModel`. El nombre se confunde con `registry.go`.
- **`validInterval`** (`sessions.go:478`) es un bucle que equivale a `slices.Contains(sessionIntervals, m)`.
- **Funciones que solo usan los tests:** `hasShortcut` (`shortcut.go:28`) y `providersOf` (`providers.go:98`).
- **`diagnostics.go:96`** (`sessionsModel`) vuelve a cargar `loadLlamaCatalog()` en lugar de usar el catálogo inyectado (`env.llama.catalog`), como hacen `installed.go` y `uninstall.go`.
- **Comentarios:**
  - `service.go:147-149`: el comentario de `Uninstall` quedó encima de `UninstallPreview`, y `Uninstall` no tiene ninguno.
  - `unicorn_toml.go:22-23`: el comentario de `resetIncompatible` no dice qué hace la función (restablece los archivos que el CLI nuevo ya no acepta y devuelve sus nombres).

## Decisiones

- **`install.go` `update(env, ui) (Result, error)`** (nueva) con la secuencia de `Update`. `ManagerService.Update` queda en `s.run(…, update)`, igual que `Install`.
  - La comprobación `State().Foreign` va a `update` con `currentState(env)`.
  - `appliedRequest` (`service.go:129`) se mueve a `install.go` si solo la usa `update`.
- **Archivos nuevos (se mueve código, no se reescribe):**
  - `archive.go`: la extracción de comprimidos.
  - `sessions_topics.go`: navegación y edición de temas, con sus tipos.
  - `sessions_config.go`: `sessionsSetup`, `readSessionsSetup`, `writeSessionsSetup`, `writeSessions`, `sessionsConfig`, `readSessionsConfig` y `validInterval`.
  - `profiles.go`: el descubrimiento de perfiles y el tipo `profiles`.
  - `installed.go` → `llama_inventory.go`. `SessionsRemoveModel` y `forgetSessionsKey` van a `sessions.go`, porque son de la memoria de sesiones.
- `boolRank` queda junto a su único uso (`SessionsPlan`). `deref` y `derefString` se reemplazan por una genérica `valueOr[T any](p *T) T`, o se quedan si así se lee peor. Van donde se usan (calibración).
- **`hasShortcut` y `providersOf`** pasan a `helpers_test.go`. Si `providersOf` documenta el orden de las etapas, se reconsidera, pero no hay uso en producción que lo justifique.
- **`sessionsModel(home)`** recibe el catálogo, o la `environment`, para no releer el JSON embebido.
- **Tamaño objetivo:** ningún archivo de producción supera ~350 líneas después de mover, salvo que dividirlo separe algo que se lee junto. Ese caso se anota.

## Tareas

- [x] **Instalación:** `update` en `install.go` y `Update` delgado en `service.go`. Corregir los comentarios de `Uninstall` y `UninstallPreview`.
- [x] **Mover a archivos nuevos:** `archive.go`, `sessions_topics.go`, `sessions_config.go` y `profiles.go`. Renombrar `installed.go` → `llama_inventory.go`, y `installed_test.go` → `llama_inventory_test.go`.
- [x] **Helpers:**
  - `validInterval` con `slices.Contains`;
  - los helpers de `sessions.go` junto a su uso;
  - `hasShortcut` y `providersOf` a los tests.
- [x] **Catálogo y comentarios:** `sessionsModel` con el catálogo inyectado, y el comentario de `resetIncompatible`.
- [x] **Docs:** en `.litespec/docs/instalador.md`, actualizar las rutas que nombra (`installed.go`, `llama.go`, `sessions.go`) si cambian. Lo mínimo.

## Aceptación

- Requerido: `gofmt -l .` vacío, `go vet ./...` y `go test ./...` ok. Los tests que ya existen de actualización (`service_test.go`), llama, sesiones y desinstalación pasan sin cambios de expectativa.
- Requerido: `wc -l *.go` (sin `_test`) para ver los tamaños. `grep -n "loadLlamaCatalog()" *.go` (sin `_test`) solo en `defaultLlamaSystem` / `llama.go`.
- La API exportada de `ManagerService` no cambia: después de `wails3 generate bindings`, el diff de `frontend/bindings` queda vacío salvo el orden de los archivos fuente.

## Resultado de checks

- `gofmt -l .` vacío, `go vet ./...` ok, `go test ./...` ok (2026-12-09).
- **API de `ManagerService`:** las firmas exportadas de antes y de ahora (49 métodos) son idénticas. Lo comparé contra `HEAD` en lugar de correr `wails3 generate bindings`, porque `frontend/` está fuera del alcance de esta cadena. Los bindings no cambian.
- `loadLlamaCatalog()` en producción: solo en `llama.go`.
- Tamaños: `sessions.go` 460 líneas, `json_edit.go` 421 y el resto menos de 310.
- `TestDiagnoseListsTheSessionsModelOnlyWhenItIsOnDisk` ahora inyecta el catálogo en `env.llama.catalog`, como hacen los demás tests.

**Hecho:**
- `update(env, ui)` en `install.go`, con `appliedRequest` movido ahí. `Update` en `service.go` quedó en 8 líneas.
- Comentarios corregidos: `Uninstall`/`UninstallPreview` (`service.go`) y `resetIncompatible` (`unicorn_toml.go`).
- **Archivos nuevos:**
  - `archive.go`: extracción de `.zip` y `.tar.gz`, 178 líneas sacadas de `llama.go`.
  - `sessions_topics.go`: temas, notas, edición y exclusión, 116 líneas.
  - `profiles.go`: detección de perfiles, `profileKind` y el tipo `profiles`, que antes estaba en `plan.go`.
- `installed.go` pasó a `llama_inventory.go`, y su test a `llama_inventory_test.go` (los dos con `git mv`, en stage).
- **Unificaciones:**
  - `disableSessions(forget ...string)` reemplaza a `disableSessions` y `forgetSessionsKey`. `SessionsRemoveModel` pasó a `sessions.go`.
  - `profilesOf(kind)` repetía el `switch` de `profiles.of`. Ahora es `env.allProfiles().of(kind)` en `state.go`, y la función se borró.
- **Helpers:**
  - `validInterval` con `slices.Contains`.
  - `boolRank` se borró: el orden de `SessionsPlan` usa un `rank` local.
  - `deref` y `derefString` pasaron a ser un `valueOr[T]` genérico junto a la calibración.
  - `hasShortcut` y `providersOf` pasaron a `helpers_test.go`.
  - `sessionsModel(home, catalog)` recibe el modelo del catálogo inyectado.
- **Docs:** `instalador.md`, rutas y tabla de archivos.

**Decisiones (aclaración del usuario: no fragmentar):**
- **`sessions_config.go` no se creó.** La lectura y escritura de `sessionsSetup` y `[sessions]` (unas 50 líneas) se lee junto con activar y ajustar, y habría quedado un archivo mínimo. Por eso `sessions.go` queda en 460 líneas, con tipos, estado, activación, ajustes, corridas y configuración, todo sobre el mismo tema.
- `json_edit.go` (421) no se divide: es una sola pieza, el editor de JSON por posición.

Docs: instalador. `Update` delega en `update` (`install.go`). Los perfiles se detectan en `profiles.go` y la extracción de comprimidos está en `archive.go`. La página Instalados usa `llama_inventory.go`, y lo guardado de la memoria de sesiones se navega desde `sessions_topics.go`.
