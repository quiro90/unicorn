# 00 · Base Wails 3 y compilación de `unicorn-manager`

Estado: done · Requiere: —

## Resultado

`installer/` compila a `unicorn-manager[.exe]`, que abre una ventana Wails 3 sin marco con la barra propia del template (logo, título, tema, minimizar, maximizar, cerrar) y un contenido vacío. `build.ps1` y el CI la generan en Windows, Linux y macOS. Este paso no toca la lógica; el modo terminal se borra en el 01.

## Decisiones y restricciones

- Mismo módulo Go (`installer/go.mod`), `package main`. Wails 3 con versión alpha **fija** en `go.mod` (nada de `@latest` en el build).
- Frontend nuevo en `installer/frontend/` (Svelte + TS, Vite). `frontend/dist` se embebe con `//go:embed all:frontend/dist`. `node_modules/` y `frontend/dist/` no se versionan; `package-lock.json` sí.
- **Build sin el CLI `wails3`:** `build.ps1` corre `npm ci` + `npm run build` en `frontend/` y después `go build` (con `-H windowsgui` en Windows). El CLI `wails3` solo se usa en desarrollo para `wails3 dev` y para regenerar los bindings TS, que se versionan en `frontend/bindings/`. Así el CI necesita Node y Go, no `wails3`.
- **Linux:** el CI instala las dependencias de GTK/WebKit que pida la versión fijada de Wails 3 (hoy `libgtk-3-dev libwebkit2gtk-4.1-dev`; confirmarlo con su doc).
- Nombre: `installerName()` (`binary.go`) pasa a `unicorn-manager[.exe]`; `copySelf` copia con ese nombre. Nada de limpiar la copia vieja `unicorn-installer` (sin legado).
- Diseño: copiar `unicorn-manager-v3.html` del usuario a `installer/design/unicorn-manager-v3.html` como referencia (no se compila). Logo desde `assets/unicorn.logo.png`, copiado a `frontend/src/assets/` por el build o importado por ruta relativa; ícono de la app (`.ico`/`.icns`/`.png`) generado desde ese logo.
- Sin consola ni argumentos: `main.go` abre siempre la ventana.
- Autorización de descarga ya dada (wails3, paquetes npm).

## Tareas

- [x] Agregar Wails 3 (versión fija) y crear `installer/frontend/` Svelte + TS con Vite; `.gitignore` para `node_modules/` y `dist/`.
- [x] `main.go`: `application.New` con ventana sin marco (~1100×720, mínimo ~900×600) y el frontend embebido. Mientras no se haga el 01, el camino de terminal puede quedar sin llamar.
- [x] Shell visual: barra propia arrastrable (`--wails-draggable`), botones de ventana, toggle de tema guardado en `localStorage`, tokens de color/tipografía del template en CSS.

- [x] `installerName()`/`copySelf` → `unicorn-manager`; tests de `binary.go` ajustados.
- [x] `build.ps1`: frontend + `go build`, salida `dist/unicorn-manager[.exe]`, paquete con ese nombre.
- [x] `.github/workflows/release.yml`: `setup-node`, deps de Linux, build del frontend antes de `go vet`/`go test` (el embed lo necesita) y del paquete en los 3 sistemas.
- [x] Copiar el template a `installer/design/`.

## Aceptación

- Requerido: `pwsh -File installer/scripts/build.ps1` genera `installer/dist/unicorn-manager.exe`; al abrirlo se ve la ventana con barra propia, se puede arrastrar, minimizar, maximizar, cerrar y cambiar tema.
- Requerido: la versión (`-X main.version`) se ve en la ventana.
- Requerido: `gofmt -l .`, `go vet ./...`, `go test ./...` en `installer/` (con `frontend/dist` construido).
- CI: el workflow compila en los 3 sistemas (lo corre el usuario al hacer push).

## Verificación

- Wails **v3.1.0** (ya estable, no alpha) fija en `go.mod`; Go del módulo pasa a 1.26 (lo exige Wails). Plantilla `svelte` de `wails3 init` como base.
- `go build` con `-H windowsgui` → `dist/unicorn-manager.exe`; abierto con `UNICORN_HOME` temporal: ventana "Unicorn Manager" viva a los 6 s, sin escribir nada (2026-12-04). Barra propia, tema, minimizar/maximizar/cerrar revisados en la vista previa del navegador; arrastre real sin verificar.
- `GOOS=linux`/`darwin` con `-tags purego` compilan. CI: Node 24, GTK/WebKit en Linux, `npm run check` y `build` antes de `go vet`/`go test` (lo corre el usuario al hacer push).
- Versión visible en la barra (`managerVersion`). Ícono: `build/appicon.png` (512 px del logo) y `rsrc_windows_*.syso` con ícono y manifiesto.

Docs: instalador.md — compilación sin `wails3` (npm + go build, bindings y `.syso` versionados); Wails v3.1.0 y Go 1.26.

## Continuación

Hecho. El arrastre de la ventana real queda en la prueba a mano del usuario (paso 06).
