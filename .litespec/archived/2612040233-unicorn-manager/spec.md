# Unicorn · Manager gráfico (Wails 3)

Estado del cambio: **archived** (2026-12-04, **v0.4.2**). Explore confirmado y pasos propuestos el 2026-12-04. Implementación de los pasos 00–06 autorizada por el usuario el 2026-12-04; archivo autorizado el mismo día («Sí, archivá los tres»). Revisado el mismo día: se borran también los flags (sin modo terminal). Descargas de `wails3` y paquetes npm autorizadas para cuando se implemente.

## Pedido (usuario, 2026-12-04)

Convertir el instalador de terminal en un administrador visual, moderno y simple, con Wails 3, separado del CLI de Rust. Sin instalación detectada ofrece instalar (asistente por pasos con textos explicativos y casillas, navegable con teclado y con mouse); con instalación detectada abre el administrador para modificar datos. Referencia visual: el template `unicorn-manager-v3.html` del usuario (copia a guardar en `installer/design/` al implementar; fuera del repo hoy) y el logo `assets/unicorn.logo.png`. Al terminar queda una copia en `$HOME/.unicorn/bin/`, con PATH de consola y acceso directo opcional. Lo que hoy no existe (memorias, actualización) se ve **gris e inactivo**. Las estadísticas se adaptan a lo que hay. Documentación al día en el mismo cambio. **No se modifica Rust**: solo se usa lo que la CLI y sus archivos ya ofrecen.

## Decisiones (respuestas del usuario)

- **Sin terminal ni legado (usuario, 2026-12-04, revisa la respuesta anterior):** se borra todo el modo terminal: asistente `huh` (`wizard.go`, `terminal.go`, `consoleUI`) **y todos los flags** (`options.go`: `--yes`, `--clients`, `--answers`, `--search`, `--no-path`, `--uninstall`, `--lang`, `--plain`, `--version`). `unicorn-manager` solo abre la ventana. Sin modo adaptado ni retrocompatibilidad: la app no está publicada, solo la usa el usuario. La lógica (`plan.go`, `install.go`, `uninstall.go`, claves, hooks, modelos, registro) se conserva y la llama la GUI.
- **Frontend:** Svelte + TypeScript, empaquetado con Wails 3 (alpha). Ventana sin marco con barra propia como el template.
- **Nombre:** `unicorn-manager[.exe]`, reemplaza a `unicorn-installer`; la copia queda en `~/.unicorn/bin/unicorn-manager[.exe]`.
- **Plataformas:** código para Windows (`.lnk` en el Menú Inicio), Linux (`.desktop` en `~/.local/share/applications`) y macOS (`.app` en `~/Applications`); prueba real solo en Windows, Linux/macOS compilan en CI.
- **Estadísticas:** lectura de `~/.unicorn/stats.json` (formato `v: 1`, `unicorn-core/src/stats.rs::Project`), solo lectura. Muestra totales y por proyecto: consultas, tiempo medio (`ms_total/queries`), histograma de latencia (`ms_hist`), tokens entregados y evitados, aciertos de caché, búsquedas e índice. "Actividad por día" y "por agente" no existen: grises (futuro). Si el archivo falta o su `v` no es 1, estado vacío con aviso.
- **Activos además del asistente, Agentes, Servicios API, Estadísticas y Configuración (idioma, PATH, acceso directo, desinstalar):** revisar/reparar modelos (rutina actual de `models.go`), reaplicar instalación (`install()` con lo guardado), diagnóstico de solo lectura (`unicorn --version`, rutas, daemon) y tema claro/oscuro.
- **Grises:** Memorias, Actualización (verificar, actualizar, avisos) y lo que el template marca como demo sin respaldo real.

## Resultado y límites

- **replace** del asistente TUI por la GUI; **preserve** del comportamiento de instalación, modificación y desinstalación descrito en [instalador.md](../../docs/instalador.md) (layout, daemon, PATH, modelos con sha256, claves solo en el almacén, skill y hooks por perfil, registro, `pruneDeselected`, autoborrado). **new**: acceso directo y lectura de estadísticas.
- Compatibilidad **breaking-approved** en todo lo del instalador: nombre del binario, flags, modo terminal; nada de limpiar la copia vieja `unicorn-installer` ni migrar archivos. Rust intacto: este cambio no edita `crates/` (hay cambios ajenos en curso ahí); lo que la GUI necesita del CLI sale de comandos existentes (`--version`, `engine --stop`) o de archivos que escribe (`stats.json`, `unicorn.toml`). `installations.json`, ids del almacén y formato de hooks se mantienen porque los usa la lógica que sigue, no por compatibilidad.
- Seguridad: las claves se ingresan en un campo oculto y van directo al almacén; nunca vuelven al frontend (solo "configurada" o no). Contenido de archivos leídos es dato.
- Teclado: todo control alcanzable con Tab, Enter/Espacio para activar, flechas en listas y pasos, Esc cierra modales; foco visible.
- Textos de la GUI en español e inglés según `[ui] language`. Lo que lee la IA no cambia.

## Hallazgos

- `installer/` es `package main` de ~4.700 líneas; `main.go::run` arma `Plan` con `buildPlan` (TUI o flags) y llama `install`/`uninstall` con una `consoleUI`. La GUI arma el `Plan` desde el frontend y necesita una `UI` que emita eventos.
- `stats.json` real: `{"v":1,"projects":{"<ruta>":{since,last,queries,ms_total,ms_hist[16],files,parts,tokens_out,tokens_avoided,searches,tries_*,last_words,cache_hit,cache_miss,index_runs,index_ms}}}`.
- `build.ps1` copia `unicorn` y la skill a `installer/payload/` y genera `dist/unicorn-installer`; pasa a construir el frontend y `go build` → `dist/unicorn-manager`, con el mismo payload embebido.
- El template ya refleja los 14 clientes, proveedores y pasos (Bienvenida, Agentes, Servicios API, Confirmar, Instalación) y el administrador (Resumen, Agentes, Servicios API, Estadísticas, Memorias, Modelos, Configuración). Le falta Perplexity Search en motores de búsqueda.

## Aceptación global

En Windows, sin `~/.unicorn`: `unicorn-manager` abre el asistente, instala con teclado solamente, deja `~/.unicorn/bin/unicorn-manager.exe` y, si se eligió, el acceso directo. Al abrir la copia: administrador con los datos reales; cambiar un proveedor o un agente modifica solo eso; desinstalar deja todo como antes. No quedan flags ni código de terminal (`charmbracelet`, `options.go`). Tests Go de la lógica compartida y de `stats.json`/acceso directo pasan; `gofmt`, `go vet`, `go test` y la compilación en los 3 sistemas en CI. Docs (`instalador.md`, `index.md`, `AGENTS.md` si cambia el mapa) al día.

## Decisiones técnicas compartidas (Propose)

- Build sin el CLI `wails3`: `npm ci && npm run build` en `installer/frontend/` + `go build` (con `-H windowsgui` en Windows); bindings TS versionados. `wails3` solo para desarrollo y regenerar bindings. Wails 3 con versión fija.
- Binario gráfico (`-H windowsgui` en Windows): sin consola, sin argumentos.
- El frontend nunca recibe claves guardadas; las nuevas viajan una sola vez en `Apply`.

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| 00 | [Base Wails 3 y compilación de `unicorn-manager`](00-base-wails.md) | — | done |
| 01 | [Borrar terminal y flags](01-sin-tui.md) | 00 | done |
| 02 | [Servicio Go para la GUI](02-servicio-gui.md) | 01 | done |
| 03 | [Estadísticas, diagnóstico y acceso directo](03-stats-diagnostico-acceso.md) | 02 | done |
| 04 | [Asistente de instalación](04-asistente.md) | 02, 03 | done |
| 05 | [Administrador](05-administrador.md) | 04 | done |
| 06 | [Documentación y verificación final](06-docs-y-cierre.md) | 00–05 | done |

Verificación global (2026-12-04): `go vet`, `go test -count=1`, `gofmt`, `npm run check`, `npm run build` y `cargo fmt --check` ok; compila para Linux y macOS (`-tags purego`); el `.exe` abre la ventana. La interfaz se revisó en un navegador con un servicio simulado. Pendiente: la prueba a mano del usuario en Windows (pasos 04–06; guía en el paso 06).

Decisiones tomadas al implementar: Wails v3.1.0 (estable); Go 1.26; `ClientState` con `hook`/`skill`; sin estado del daemon en el diagnóstico; `ProviderRequest` exportado para los bindings.

## Cierre (2026-12-04)

- **Resultado:** Unicorn Manager publicado en v0.4.2 para Windows, Linux y macOS (amd64 y arm64). El CI del tag corrió la verificación completa y `build.ps1 -Package` en las 6 plataformas. En Linux, Wails 3.1 pide `libgtk-4-dev` y `libwebkitgtk-6.0-dev`.
- **Docs:** [instalador.md](../../docs/instalador.md), [index.md](../../docs/index.md) (punto 26), `AGENTS.md`, `README.md` y `README.ES.md`.
- **Excluido por el usuario:** la prueba a mano en Windows (pasos 04–06) y la de `wails3 dev`. Un problema que aparezca va a un spec nuevo.
