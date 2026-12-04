# 03 · Estadísticas, diagnóstico y acceso directo

Estado: done · Requiere: 02

## Resultado

Tres capacidades nuevas detrás de `ManagerService`, sin tocar Rust: estadísticas leídas de `~/.unicorn/stats.json`, diagnóstico de solo lectura y acceso directo al manager por sistema.

## Estadísticas (`stats.go`, nuevo)

- Lee `<home>/stats.json` (solo lectura). Formato `v: 1` de `crates/unicorn-core/src/stats.rs::Project`: `since, last, queries, ms_total, ms_hist[16], files, parts, tokens_out, tokens_avoided, searches, tries_min, tries_max, tries_cur, last_words, cache_hit, cache_miss, index_runs, index_ms` por ruta de proyecto.
- `Stats()` devuelve totales y por proyecto (ordenados por consultas): consultas, tiempo medio (`ms_total/queries`, 0 si no hay), histograma de latencia, tokens entregados y evitados, % de caché (`hit/(hit+miss)`), búsquedas, primera y última consulta. Los límites de los 16 baldes de `ms_hist` se copian de `stats.rs` con un comentario que lo cite.
- Archivo inexistente → `available: false`; `v` distinto de 1 o JSON inválido → `available: false` con motivo. Nunca escribe.

## Diagnóstico (`diagnostics.go`, nuevo)

- `unicorn --version` del binario instalado (con timeout corto), rutas y si existen, PATH presente, modelos presentes con tamaño (sin recalcular sha; eso es `VerifyModels`), y si el daemon responde. Supuesto: no hay comando de estado del daemon; se informa "desconocido" salvo que exista un indicio barato en `engine.rs` (lock/pid en `~/.unicorn`): confirmarlo leyendo `crates/unicorn-core/src/engine.rs` sin modificarlo.

## Acceso directo (`shortcut_*.go`, nuevo)

- Windows: `.lnk` en `%APPDATA%\Microsoft\Windows\Start Menu\Programs\Unicorn Manager.lnk` apuntando a `~/.unicorn/bin/unicorn-manager.exe`, con ícono. Implementación: COM `WScript.Shell` vía `go-ole` si ya es dependencia (de Wails), si no PowerShell con argumentos sin interpolar texto del usuario.
- Linux: `~/.local/share/applications/unicorn-manager.desktop`.
- macOS: `~/Applications/Unicorn Manager.app` mínimo (Info.plist + ejecutable/symlink a la copia). Supuesto: alcanza para abrirlo desde Launchpad; sin verificar en una Mac real.
- Se registra en `installations.json` (`kind: shortcut`) y `uninstall()` lo quita.

## Tareas

- [x] `stats.go` + tests con archivos de ejemplo (real, vacío, `v: 2`, inválido).
- [x] `diagnostics.go` + test con un binario falso inyectado vía `environment`.
- [x] `shortcut_windows.go`, `shortcut_linux.go`, `shortcut_darwin.go`; `environment` inyecta la carpeta destino; tests que crean y quitan (en Windows, con la carpeta de prueba).
- [x] Registro `kind: shortcut` y borrado en `uninstall()`.

## Aceptación

- Requerido: `go test ./...` con los casos de arriba.
- Requerido (Windows): `SetShortcut(true)` deja el `.lnk` en el Menú Inicio y abre el manager; `SetShortcut(false)` y desinstalar lo quitan.

## Verificación

- `stats.go` (`TestStatsReadsTheFileWithoutWriting`: falta, otra versión, totales, promedios, sin escribir). `diagnostics.go` (`TestDiagnoseReportsInstallation`). El daemon no se informa: no hay comando de estado y el pipe depende de un hash interno de `engine.rs`.
- Acceso directo: Windows con `go-ole` (dependencia de Wails) — los tests crean un `.lnk` real en una carpeta temporal; Linux `.desktop` con ícono; macOS `.app` mínimo (sin verificar). Registro `kind: shortcut` y desinstalación (`TestUninstallRemovesTheShortcut`, `TestSetShortcutAndPathToggle`).
- `proc_*.go`: los comandos hijos (`unicorn --version`, `engine --stop`) no abren consola.

Docs: instalador.md — estadísticas de `stats.json` v1 en solo lectura, diagnóstico, acceso directo por sistema.

## Continuación

Hecho. Menú Inicio real y `.app` de macOS en la prueba del usuario.
