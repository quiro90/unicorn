# Manager · Instalados, motor visible y flujo de Sesiones más claro

Estado del cambio: **done** (cerrado el 2026-12-06). Iniciado el 2026-12-05. Alcance acordado en la charla del 2026-12-05. Implementación autorizada por el usuario el 2026-12-05 («si aplicalo todo», pasos 01–04). Archivo autorizado por el usuario el 2026-12-06 («podriamos archivarlo»).

## Objetivo

Que el Manager muestre qué está instalado, qué se usa y qué se puede hacer con cada cosa, sin sumar opciones. El diseño general no cambia: se reordena y se completa.

- Siempre se ve qué `llama-server` usa la memoria de sesiones: ruta, build, aceleración y origen. Se puede cambiar por otro encontrado, borrar los que bajó Unicorn y bajar otra build.
- La sección **Modelos** pasa a llamarse **Instalados** y tiene dos pestañas: **Modelos** y **Programas**.
- **Memorias › Sesiones** queda más limpia, sin perder ninguna función.
- **Resumen** y **Estadísticas** dejan de mostrar cosas que no existen.

## Acuerdo (Explore)

Pedido del usuario: «demasiadas opciones», pero sin ocultar nada; no se ve qué `llama-server` se usa, ni dónde cambiarlo o desinstalarlo; el cuadro «actualización diaria» de la Home no se entiende. Pidió no hacer grandes cambios.

El usuario confirmó lo siguiente:

- **Instalados** reemplaza a «Modelos», con las pestañas Modelos y Programas.
  - Los **Blink** no se borran: se ven y se revisan.
  - **Borrar Gemma** desactiva la memoria de sesiones.
  - **Borrar el `llama-server` en uso** también desactiva la memoria de sesiones.
- **Sesiones** muestra una franja de estado con el motor en uso y un botón **Cambiar**. La activación se presenta en 3 pasos: Motor, Modelo, Frecuencia. Una vez activa, la pantalla muestra el estado, las acciones y lo guardado. La gestión de programas queda en Instalados. Las dos pestañas de Memorias tienen que quedar prolijas.
- **Descartado:** ofrecer borrar archivos al desactivar. El espacio de la base se maneja como hoy: tope, poda del 90 % al 75 % y «Vaciar».
- **Home:** se sacan los cuadros «Próximamente» y se reemplazan por un resumen corto de Estadísticas. Lo que está desactivado o no existe no se muestra.
- **Docs:** se actualizan en el mismo cambio, como pide AGENTS.md.

## Continuidad

- **extend:**
  - el servicio Go (`installer/sessions.go`, `installer/llama.go`);
  - las vistas `Sessions.svelte`, `Home.svelte` y `Stats.svelte`.
- **replace:**
  - la página `models` (`Models.svelte`) pasa a ser la página `installed` (nueva);
  - en Sesiones › Avanzado, el campo de texto de la ruta de `llama-server` se reemplaza por la franja de estado y por Instalados › Programas.
- **Compatibilidad:** not-applicable. Es interfaz interna del Manager y los bindings TS se regeneran.
- **Formatos que se preservan:** `unicorn.toml [sessions]` y `memory/sessions-setup.json`.
- **Se quitan:**
  - los cuadros «Próximamente» de Home y Estadísticas;
  - el selector de intervalo duplicado en Sesiones activa;
  - el texto y la etiqueta que hablan de «Modelos» como página.
- **Reglas fijas:** nunca se borra un `llama-server` externo (fuera de `~/.unicorn/llama`), ni un Blink.

## Aceptación global

Con la memoria de sesiones activa:

- Sesiones muestra `llama-server <build> · <aceleración> · <origen>` y el modelo, sin abrir Avanzado.
- En Instalados › Programas se puede:
  - elegir otro `llama-server` encontrado, y el Manager ofrece calibrar;
  - bajar la build de CPU;
  - borrar la build de Unicorn que no está en uso.
- Borrar el que está en uso, o Gemma, pide confirmación, desactiva la memoria y conserva las notas.
- Los Blink no tienen botón Borrar.
- Resumen y Estadísticas no muestran ningún «Próximamente».
- Pasa la verificación completa de AGENTS.md: Rust sin cambios, frontend `check` y `build`, y Go `gofmt`, `vet` y `test`.

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| 01 | [Servicio: inventario y gestión de `llama-server` y Gemma](01-servicio-inventario.md) | — | done |
| 02 | [Página Instalados (Modelos · Programas)](02-instalados.md) | 01 | done |
| 03 | [Sesiones: franja de estado, activación en 3 pasos, Avanzado solo flags](03-sesiones.md) | 01 | done |
| 04 | [Resumen y Estadísticas sin placeholders](04-resumen-estadisticas.md) | 02, 03 | done |

Las vistas de referencia en `installer/design/` se ajustan solo si el usuario lo pide.

## Verificación global (2026-12-05)

- Go: `gofmt -l .` vacío, `go vet ./...` ok, `go test ./...` ok.
- Frontend: `npm run check` con 0 errores y `npm run build` ok.
- Rust: `cargo fmt --all --check` ok; `cargo clippy --workspace --all-targets -- -D warnings` sin avisos; `cargo test --workspace` ok (22 + 8 + 411 + 17 tests).
- **Sin verificar en la ventana real**, a cargo del usuario con `wails3 dev` o un build:
  - Instalados: usar, bajar y borrar un `llama-server`, y borrar Gemma;
  - la franja de Sesiones;
  - la tarjeta Uso del Resumen.
- Alcance extra con el mismo criterio que pidió el usuario: se quitaron las filas «Próximamente» de Configuración.

## Cierre (2026-12-06)

- **Resultado:** la página Instalados (Modelos · Programas) reemplaza a Modelos; Sesiones muestra el motor en uso y se activa en 3 pasos; Resumen y Estadísticas no muestran funciones que no existen.
- **Verificación:** la global de arriba sigue vigente. Después solo cambió código de la memoria de sesiones (Rust), y esa verificación completa también pasó (411 + 22 + 17 + 8; Go ok). El frontend no cambió desde `npm run check` y `npm run build`.
- **Docs:** `.litespec/docs/instalador.md` (Instalados, franja de Sesiones, Resumen; «Sin verificar» con la prueba en la ventana real).
- **Pendiente fuera del cambio:** la prueba en la ventana real de Instalados, la franja de Sesiones y la tarjeta Uso, con el próximo release.
