# Unicorn · Opciones avanzadas en el Manager

Estado del cambio: **done** (2026-12-05). Implementación autorizada (pasos 01–05); archivo autorizado («marcá todo OK si pasan los tests y archivá», 2026-12-05).

## Resultado

En el Manager, una sección nueva **Avanzado**, última del menú lateral, permite ajustar cuánto devuelve Unicorn y cuánto ruido entra, sin editar archivos a mano. Todo lo que muestra se lee de `~/.unicorn/unicorn.toml` y lo valida Rust. Por defecto, los valores de hoy: sin tocar nada, la salida no cambia.

Fuera de alcance: los pesos internos calibrados con `admin eval` (BM25F, k1/b, bonos, MMR λ, RRF K, umbrales semánticos y de la memoria de sesiones, cortes de fragmento `EXCERPT_*`, `FOOTER_TOKENS`, `LINE_CHARS`). Quedan como constantes.

## Acuerdo (Explore)

Charla del 2026-12-05:

- **Pedido:** una opción «avanzado» en el menú lateral para modificar los parámetros de ranking, tokens máximos, top de archivos, etc.
- **Alcance elegido:** tabla A (lo que ya se lee de `unicorn.toml`) + B1 (ruido y exclusiones) + B2 (cantidades de anexos, recall y archivos rankeados). Todo lo de C queda fijo («no se toca»).
- **Presentación:** ordenada y fácil de entender. Nombre en lenguaje común con una descripción breve de qué hace y en qué afecta; el nombre técnico, el rango y el valor por defecto al pasar el mouse. Dos pestañas, **Búsqueda y lectura** y **Web**, para que no se junte todo.
- **Advertencia general** visible en ambas pestañas: «Modificá estos valores solo si sabés qué hacen: cambiarlos puede producir resultados no deseados.» (texto en es/en).
- **Valores por defecto:** los de hoy; se pueden limitar con rangos.
- **Estética:** la de la app (componentes y estilos existentes).
- **Supuestos aceptados** («hacé el propose» tras proponerlos):
  1. Los ajustes semánticos de `config.toml` pasan a `unicorn.toml` `[semantic]` y `config.toml` deja de existir.
  2. El Manager escribe solo el archivo del usuario; el del proyecto puede pisar valores a mano y la pantalla lo aclara.
  3. Exclusiones propias como lista de globs (`[search] exclude`), respetadas por el motor, el respaldo interno y aplicadas sobre la salida de las herramientas reales (sin tocar sus flags).
  4. Los cortes de fragmento (B3) quedan fijos.

**Anexo (2026-12-05), solo presentación del Manager, sin tocar funcionalidades:** quitar el «Próximamente» de Memorias. Al activar la memoria de sesiones, que la barra de título siga usable (mover, minimizar, maximizar), que el cierre quede bloqueado mientras trabaja y que el progreso sea una notificación discreta que no bloquee la app. Con Gemma descargado, que aparezca en Modelos. → paso 05.

Explore: **confirmado**. Autorizaciones: implementación **sí**, pasos 01–05 con los rangos propuestos («si está bien, aplicalo», 2026-12-05); archivo **sí**, si pasan los tests, dejando la revisión en la app para después del release.

## Decisiones compartidas

- **Rust es la fuente de verdad** de claves, valores por defecto y rangos. El Manager no los repite: los pide a un subcomando oculto (`unicorn settings`, paso 02). Las descripciones es/en viven en el frontend, por clave.
- **Rangos:** los propone el paso 01 (tabla). Un valor fuera de rango es un error al leer, como hoy.
- **`admin eval` mide con los valores por defecto**, no con la configuración del usuario: la calibración sigue siendo reproducible.
- `[semantic]` y `[recall]` siguen la regla de `[sessions]`: `[semantic]` solo en el archivo del usuario (el daemon es global); `[recall]` puede ir en ambos.

## Continuidad

- `extend` `unicorn.toml` (`config.rs`): secciones nuevas `[search]`, `[recall]`, `[semantic]` y claves nuevas en `[output]`; las existentes conservan nombre y valor por defecto. `preserve` la salida con la configuración por defecto (los tests actuales de `run/` y `page` siguen pasando sin cambios).
- `replace` `<home>/config.toml` y `neural::Config::load` por `[semantic]`: **breaking-approved** (regla del proyecto, sin retrocompatibilidad; el archivo viejo se ignora y se borra su mención en docs). El Manager no lo escribía.
- `new` pantalla Avanzado y API del Manager. `preserve` el resto de las pantallas; Ctrl+1…7 pasa a Ctrl+1…8.

## Aceptación general

- Sin `unicorn.toml`, `cargo test --workspace` pasa y la salida no cambia.
- Cambiar cada valor en la pantalla Avanzado lo escribe en `~/.unicorn/unicorn.toml`, conserva el resto del archivo y se nota en la salida (ejemplos por paso).
- Un valor fuera de rango no se guarda y la pantalla muestra el error de Rust.
- «Restablecer» deja la clave fuera del archivo (vuelve al valor por defecto).
- Verificación global de `AGENTS.md` (cargo fmt/clippy/test, frontend check/build, gofmt/vet/test).

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| [01](01-configuracion-nucleo.md) | `unicorn.toml` controla A + B1 + B2 (incluye `[semantic]` y exclusiones) | — | done |
| [02](02-catalogo-cli.md) | `unicorn settings` oculto: catálogo JSON y validación | 01 | done |
| [03](03-manager-go.md) | API del Manager para leer, guardar y restablecer | 02 | done |
| [04](04-pantalla-avanzado.md) | Pantalla Avanzado con pestañas, ayudas y advertencia | 03 | done |
| [05](05-presentacion-memoria.md) | Memoria en el Manager: sin «Próximamente», activación como aviso discreto, Gemma en Modelos | — | done |

## Verificación global (2026-12-05)

- `cargo fmt --all --check` ok; `cargo clippy --workspace --all-targets -- -D warnings` limpio; `cargo test --workspace --no-fail-fast`: 22 + 8 + 410 + 17 ok, 0 fallas (en la primera corrida del paso 01, `sources::net_tests::times_out_on_a_slow_server` falló por tiempo y después pasó solo y en esta corrida).
- `installer/frontend`: `npm ci`, `npm run check` (0 errores, 0 avisos), `npm run build` ok. `installer`: `gofmt -l .` vacío, `go vet ./...` y `go test ./...` ok.
- Continuidad: sin `unicorn.toml` los tests de salida previos pasan sin cambios; `config.toml` reemplazado por `[semantic]` (README es/en y docs al día).
- **Fuera del cierre (decisión del usuario):** la revisión en la app se hace tras el release y se itera con un spec nuevo si aparece algo: Avanzado (cambiar «Resultados con contenido» a 5 y ver ≤ 5 bloques en `unicorn rg`; restablecer; 0 muestra el error y no escribe; advertencia en las dos pestañas; tooltips); activar la memoria de sesiones con la ventana usable y el cierre bloqueado; Gemma en Modelos; sin «Próx.» en el menú.

## Cierre

- Verificación: todos los pasos `done`; checks globales ok (arriba). Manager compilado con `installer/scripts/build.ps1 -Version v0.5.2` → `installer/dist/unicorn-manager.exe`.
- Docs: `cli.md`, `busqueda.md`, `semantica.md`, `estado.md`, `memoria.md`, `instalador.md` (Avanzado, aviso de operaciones, Gemma en Modelos, «Sin verificar»), `index.md`; README es/en.
- Límites: errores de rango en español aunque la ventana esté en inglés; `test_weight`/`noise_weight` sin test de orden de salida; cierre del sistema (Wails `WindowClosing`) sin probar en la ventana real.
- Closure: done.
