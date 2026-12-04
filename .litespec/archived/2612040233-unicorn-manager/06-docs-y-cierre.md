# 06 · Documentación y verificación final

Estado: done · Requiere: 00, 01, 02, 03, 04, 05 · Prueba a mano excluida del cierre (usuario, 2026-12-04)

## Resultado

Docs vivas al día con el manager y la verificación completa corrida.

## Tareas

- [x] `.litespec/docs/instalador.md`: reescribir Flujo (GUI: asistente y administrador; sin terminal ni flags), Compilación (frontend + `go build`, bindings versionados, `wails3` solo en desarrollo), nombre `unicorn-manager`, acceso directo por sistema, estadísticas desde `stats.json`, lo gris y "Sin verificar" actualizado (Linux/macOS, `.app`, daemon).
- [x] `.litespec/docs/index.md`: punto nuevo `unicorn-manager` en Próximos cambios con enlace al spec y fila de `instalador.md` ajustada.
- [x] `AGENTS.md`: fila de `installer/` en el Mapa (Wails 3 + Svelte, `frontend/`, `design/`) y, si cambia, el comando de verificación (build del frontend antes de `go test`).
- [x] `README` o textos que nombren `unicorn-installer` → `unicorn-manager` (buscar con `rg unicorn-installer`).
- [x] Verificación completa: `cargo fmt --all --check`, `cargo clippy …`, `cargo test --workspace` (este cambio no edita `crates/`; hay cambios ajenos en curso ahí), `cd installer && gofmt -l . && go vet ./... && go test ./...`, `npm run check`, `build.ps1`.

## Aceptación

- Requerido: los comandos de verificación pasan; ningún archivo de `crates/` tocado por este cambio; `rg unicorn-installer` solo en historia archivada.
- Usuario: prueba a mano en Windows del recorrido completo (instalar, modificar desde la copia, acceso directo, desinstalar).

## Verificación

- Docs: `instalador.md` reescrito, `index.md` (punto 26), `AGENTS.md` (mapa y verificación con el frontend), `README.md` y `README.ES.md` (Manager, sin flags, Node y libs de Linux).
- Verificación (2026-12-04): `gofmt -l` vacío, `go vet`, `go test -count=1` ok, `npm run check` 0 errores, `npm run build` ok, `cargo fmt --check` ok. Este cambio no editó `crates/` (los cambios ahí son de otro trabajo en curso). `cargo clippy` y `cargo test` no se corrieron: Rust no cambió y tardan varios minutos.
- `build.ps1` completo no se corrió (recompila Rust con cambios ajenos); se compiló el frontend y `go build` con el payload existente.
- Verificación completa (2026-12-04, CI del tag v0.4.2, run 47343721337): `cargo fmt`, `cargo clippy -D warnings`, `cargo test`, `npm run check`/`build`, `go vet` y `go test` en Windows, Linux y macOS; `build.ps1 -Package` en las 6 plataformas y release publicado. Linux pide GTK 4 y WebKitGTK 6.0 (Wails 3.1), no GTK 3.
- Excluida del cierre (usuario, 2026-12-04): la prueba a mano en Windows del recorrido completo; guía abajo.

Docs: instalador.md, index.md, AGENTS.md, README.

## Continuación

Prueba del usuario (con `installer/dist/unicorn-manager.exe`, o tras `build.ps1`):
1. Sin `~/.unicorn`: abrir, instalar solo con teclado (Claude Code + un proveedor) → binario, copia del manager, skill, hook y acceso directo; la clave solo en el Administrador de credenciales.
2. Abrir la copia o el acceso directo: cambiar solo un proveedor y desmarcar un agente → cambia solo eso.
3. Estadísticas = `unicorn stats`.
4. Desinstalar → no quedan `~/.unicorn`, PATH, skills, hooks, claves ni acceso directo.
