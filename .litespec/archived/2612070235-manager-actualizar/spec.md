# Manager · Actualizar, cambios sin aplicar y ajustes de ventana

Estado del cambio: **done** (2026-12-07). Iniciado el 2026-12-07. Explore confirmado el 2026-12-07. Implementación autorizada el 2026-12-07 («Sí, aplicalo»: pasos 01–05). Archivo autorizado el 2026-12-07 («archiva este spec, a lo que te pedí está OK»).

## Objetivo

1. **Barra de ventana:** los botones de ventana quedan pegados al borde derecho y «Unicorn › sección» queda a la izquierda, con un margen chico. La barra es un panel fijo y el scroll del contenido empieza debajo de ella.
2. **Valores por defecto** más cortos: espacio para los mejores 700, tope de la respuesta 1000 y respuesta de una API 800 tokens.
3. **Un solo botón de aplicar o guardar, arriba**, y un aviso cuando hay cambios sin aplicar: al cerrar la app (cruz, Alt+F4 o barra de tareas) y al salir de Avanzado.
4. **Activar la memoria de sesiones** (y calibrar de nuevo) muestra el progreso en la misma tarjeta, no en un aviso flotante.
5. **Instalar o actualizar:** solo se usa el Manager de `~/.unicorn/bin/`. Otro ejecutable, con una instalación existente, solo ofrece actualizarla. PATH y acceso directo en el Escritorio pasan a ser obligatorios.

Fuera de alcance: cambiar qué instala `install` (binario, modelos, claves, skill y hooks), la desinstalación y los valores por defecto que no están en la lista.

## Acuerdo (Explore)

Charla del 2026-12-07 (pedido y respuestas del usuario):

- **Barra:** «el botón de minimizar maximizar cerrar … bien contra la derecha» y «unicorn > <seccion> un poquitito más a la izquierda… apenas dejar espacio». «Que el scroll del contenido quede bajo el top… tipo panel, … mismo aspecto».
- **Defaults:** `output.content_tokens` 700, `output.total_tokens` 1000 y `web.answer_tokens` 800. «No debe adaptar nada anterior: se da restablecer y lo deja, son valores por defecto sin legacy ni migración».
- **Aplicar:** queda solo el botón de arriba. Si se cierra la app sin aplicar, aparece «la app se va a cerrar, hay cambios sin guardar» con Descartar y Aplicar. El agente propuso y el usuario aceptó: (1) que el aviso también salga con Alt+F4 y la barra de tareas (cambio en Go); (2) que Avanzado siga el mismo criterio: Guardar arriba y aviso también al salir de la sección, porque su borrador se pierde; (3) en Agentes y API no hace falta avisar al cambiar de sección, porque lo marcado se mantiene.
- **Memoria de sesiones:** que la activación no bloquee está bien, pero «no me convence ese popup flotante… que en la misma interfaz se quede descargando ahí»; los avisos de cosas que no se pueden hacer siguen como hoy. Propuesta incluida por consistencia: «Calibrar de nuevo» (Avanzado › llama-server) igual, en su tarjeta.
- **Instalar o actualizar:** «sin instalación se instala, instalado detectado se propone actualizar (no usar), solo debe ser usable el que se ejecute desde `$HOME\.unicorn\bin\unicorn-manager.exe`». Al actualizar, se pisan `unicorn-manager.exe` y `unicorn.exe`. «Siempre instalar PATH … y siempre crear el acceso directo al escritorio… no es una opción desactivable». Propuestas incluidas: mantener también el Menú Inicio; si el Manager instalado está abierto, pedir que se cierre; con una versión igual o más vieja, el botón dice «Reinstalar» y se avisa.
- Autorizaciones: crear el spec («Sí, armalo») e implementarlo («Sí, aplicalo»), ambos el 2026-12-07. Archivo no autorizado.

## Decisiones compartidas

- **Versión instalada:** `unicorn --version` del binario de `~/.unicorn/bin/` (`env.version`). Se compara con la versión de este Manager (`main.version`), que sale de la misma versión de `Cargo.toml` que el `unicorn` que trae adentro. No se agrega un flag al Manager.
- **Actualizar = `Reapply` desde el otro ejecutable.** Ya copia el binario (`installBinary`) y el Manager (`copySelf`, que pisa `bin/unicorn-manager[.exe]` porque `self` no es el instalado) y vuelve a aplicar skill, hooks y modelos con lo elegido. Después abre el Manager instalado, desprendido, y se cierra.
- **Sin retrocompatibilidad:** `Plan.AddPath`, `Plan.Shortcut`, `draft.addPath`, `draft.shortcut`, `SetPath` y `SetShortcut` se borran. PATH y acceso directo se hacen siempre en `install`. Un `unicorn.toml` del usuario con valores viejos se respeta tal cual (es su elección); «Restablecer» toma los nuevos valores por defecto.
- **Cambios sin aplicar:** la ventana le informa a Go si hay algo sin aplicar o sin guardar (método nuevo `SetUnsaved(bool)`). `WindowClosing` cancela el cierre en ese caso y emite un evento (new `eventCloseRequested`) para que la ventana muestre el aviso. Si la elección es Descartar o Aplicar, la ventana marca «sin cambios» y cierra.

## Continuidad

- `replace`: el aviso flotante `OperationToast` por progreso dentro de la tarjeta, el acceso directo opcional en el Menú Inicio por uno fijo en Escritorio y Menú Inicio, el PATH opcional por uno obligatorio, la barra de aplicar duplicada (`ApplyBar.svelte`) por un solo botón arriba, y los valores por defecto 800, 1100 y 1000 por 700, 1000 y 800. **breaking-approved** (sin migración; regla del proyecto).
- `extend`: el cierre de la ventana (`WindowClosing` ya frena durante una operación, ahora también con cambios sin aplicar) y el arranque (`App.svelte` elige asistente o administrador; ahora también Actualizar).
- `preserve`: `install` (binario, modelos, claves, apis.toml, skill, hooks y poda), la desinstalación (que también borra el acceso directo del Escritorio), el registro y `--sessions`.

## Aceptación general

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace` pasan, con los nuevos valores por defecto.
- `installer/frontend`: `npm run check` (0 errores, 0 avisos) y `npm run build`. `installer`: `gofmt -l .` vacío, `go vet ./...` y `go test ./...`.
- Ventana real (usuario): los casos de cada paso.
- Docs al día: `instalador.md`, `cli.md`, `fuentes.md`, `estado.md` (acceso directo en el Escritorio) y README es/en donde nombran los valores por defecto o las opciones de PATH y acceso directo.

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| [01](01-barra-panel.md) | Barra como panel fijo: botones al borde derecho, título a la izquierda y scroll debajo | — | done |
| [02](02-valores-defecto.md) | Defaults 700, 1000 y 800 en Rust, con tests y docs | — | done |
| [03](03-cambios-sin-aplicar.md) | Un solo Aplicar o Guardar arriba y aviso de cambios sin aplicar (cierre y salida de Avanzado) | — | done |
| [04](04-progreso-en-tarjeta.md) | Activar y calibrar la memoria de sesiones muestran el progreso en su tarjeta | — | done |
| [05](05-actualizar.md) | Solo se usa el Manager instalado; otro ejecutable ofrece Actualizar; PATH y Escritorio obligatorios | 03 | done |

05 depende de 03 porque los dos tocan `App.svelte`, el arranque y `main.go` (`WindowClosing`). Hacer 03 primero evita pisarse.

## Verificación global (2026-12-07)

- Rust: `cargo fmt --all --check` y `cargo clippy --workspace --all-targets -- -D warnings` limpios; `cargo test --workspace`: 25 + 9 + 458 + 1 + 20, 0 fallas.
- `installer`: `gofmt -l .` vacío; `go vet ./...` y `go test ./...` ok. `installer/frontend`: `npm run check` (0 errores, 0 avisos) y `npm run build` ok. No se corrió `npm ci`, porque no cambiaron las dependencias.
- Ventana real: el usuario la revisó y la dio por buena («lo que te pedí está OK», 2026-12-07; lo informó el usuario, no lo verificó el agente).

## Cierre

- Docs: `instalador.md` (Flujo, Servicio, Ventana, Avanzado, PATH y acceso directo, Tests), `estado.md`, `cli.md`, `fuentes.md` y README es/en. `index.md` no cambia.
- Límites: sin test runner de frontend; el Escritorio en macOS y Linux no se probó en una máquina real.
- Closure: done.
