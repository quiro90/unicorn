# 04. Reinstalar sobre datos conservados

Resultado: instalar (asistente) o actualizar sobre un `~/.unicorn` con datos conservados los usa sin pedir nada. Para cada uno: **si se lee y aplica a las opciones actuales, se queda; si no, se pisa.** No hay migraciones, exportación ni adaptadores.

Prerrequisito: 03. Después de desinstalar no existen `bin/unicorn` ni `installations.json`, así que el asistente abre como instalación nueva (no "a medias") y lo conservado está en sus rutas de siempre.

## Regla por dato

| Dato | Comprobación | Si no aplica |
|---|---|---|
| `unicorn.toml`, `apis.toml` | `resetIncompatible` (ya existe: `unicorn settings|apis --check <file> --compatible`) justo después de `installPrograms`, en `install` igual que en `update` | se vacía, es decir, vuelve a los predeterminados; aviso en el registro de la operación |
| Modelo y URL de cada API en `apis.toml` | el asistente, antes de instalar, no los conoce (`readApis` necesita el CLI) | `writeApis` conserva la sección existente del proveedor cuando el plan no trae modelo ni URL y el proveedor sigue elegido; sin clave, la sección se va como hoy |
| `memory/sessions-setup.json` | `readSessionsSetup` ya ignora JSON inválido e intervalos no válidos | ya se pisa con el predeterminado |
| `[sessions]` activada | al final de `install`: si `enabled` y no falta `llama-server` ni el modelo (mismo criterio que `SessionsStatus`), se vuelve a programar la tarea con el intervalo guardado (`env.schedule.install`, con `copySelf` en Windows) | `disableSessions` (ya existe): se apaga y los datos quedan |
| Modelos Blink y Gemma | `finishInstall` → `env.models` ya verifica el sha256 y descarga lo que falte o no coincida | se descarga de nuevo |
| `llama/` | `[sessions] server` apunta a un binario que existe (ver fila de `[sessions]`) | se apaga la memoria de sesiones; "Activar" vuelve a bajar la build |
| `stats.json` | lectura de `stats::record` en el core | **comprobar** que un `stats.json` ilegible o con otra `v` se reemplaza en lugar de fallar; corregir solo si falla |
| `memory/relations.db`, `memory/sessions.db` | apertura en el core | **comprobar** que una base de otro esquema se rearma o se reemplaza en lugar de fallar; corregir solo si falla |
| Claves API | el estado ya las lee del almacén (`storedProviders`) y el asistente las muestra como configuradas | — |

## Tareas

- [x] `installer/install.go::install`: llamar a `resetIncompatible` después de `installPrograms` (el CLI ya está). Al final de `install`, reprogramar o apagar la memoria de sesiones según la tabla; si hace falta, extraer la lógica de `SessionsStatus` y `setInterval` a funciones sin `ManagerService`.
- [x] `installer/apis.go::writeApis`: conservar la sección existente cuando el plan del asistente no trae modelo ni URL para un proveedor elegido.
- [x] Core (`crates/unicorn-core`): comprobar con tests la lectura de `stats.json` inválido y de bases de otro esquema. Si ya se reemplazan, anotar la evidencia; si fallan, hacer que se pisen (sin migrar).
- [x] Tests del instalador: reinstalar con un `unicorn.toml` incompatible lo vacía y avisa; uno válido con `[output]` personalizado queda igual; `apis.toml` con modelo elegido para Gemini y su clave en el almacén conserva el modelo tras instalar; `[sessions] enabled = true` con modelo y `llama-server` presentes deja la tarea programada; sin el modelo queda `enabled = false` y sin tarea.
- [x] Docs: `.litespec/docs/instalador.md` (instalar sobre datos conservados) y `.litespec/docs/estado.md` si cambia algo de las rutas.

## Aceptación y verificación

- Requerido: `go test ./...` en `installer/` y `cargo test --workspace` si se toca el core (más `cargo fmt --all --check` y `cargo clippy --workspace --all-targets -- -D warnings`).
- Para la persona: desinstalar conservando todo, reinstalar con el asistente y comprobar en el Manager las memorias, las métricas, los avanzados, las API y la memoria de sesiones, sin descargas de modelos.

## Resultado

Hecho. `install` llama a `resetIncompatible` después de `installPrograms` y a `restoreSessions` (nuevo, en `sessions.go`) antes de los modelos; `disableSessions` pasó a ser función de `environment`. `writeApis` conserva la sección guardada de un proveedor elegido si no hay instalación completa y la elección no trae modelo ni URL. Core sin cambios: `stats/store.rs::load_from` empieza de cero con otra `v` (`another_version_starts_from_zero`); un contenido ilegible, ver abajo y `memory/db.rs::Db::open` descarta un esquema de otra versión (tests con `user_version = 99` en `memory/store.rs` y `memory/sessions/store.rs`). Tests: `TestReinstallUsesKeptConfiguration`, `TestReinstallRestoresSessionMemory`; el CLI falso de `apis_test.go` responde `--compatible` y `TestAnUnreadableFileIsLeftAloneAndResetRemovesIt` comprueba el archivo ilegible con Aplicar (Instalar ahora lo pisa, como se acordó).

Después, con aprobación de la persona: `load_from` también empieza de cero con un contenido que no se entiende (JSON roto o forma inesperada con `v: 2`); antes daba `Err` y las métricas dejaban de actualizarse. Solo un error de lectura del disco conserva el archivo. Test: `unreadable_content_starts_from_zero` (reemplaza la aserción contraria de `writing_is_safe_and_keeps_what_was_there`).

## Docs

`instalador.md` (flujo pasos 4 y 7, `writeApis`, «Reinstalar sobre lo conservado»).
