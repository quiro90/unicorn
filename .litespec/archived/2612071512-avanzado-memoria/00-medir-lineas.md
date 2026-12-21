# 00 · Medir el límite de líneas

Requiere: —

## Resultado

Una tabla con el tiempo y la salida de `unicorn rg` con `run.max_lines` en 5000, 10.000 y 20.000, y el valor por defecto decidido con ella (en `Run::default` de `crates/unicorn-core/src/config.rs`, hoy `max_lines: 5000`). El rango de `BOUNDS` (500 a 50.000) no cambia.

## Decisiones locales

- Criterio: se sube a 20.000 si el tiempo total crece menos de ~30 % frente a 5000; si no, a 10.000 con el mismo criterio; si tampoco, queda 5000.
- La medición usa un `UNICORN_HOME` temporal con un `unicorn.toml` por valor, para no tocar el estado real.
- Casos (salidas que superan 20.000 líneas):
  - una palabra común sin `.gitignore` sobre un árbol grande, por ejemplo `unicorn rg -n "function" installer/frontend/node_modules --no-ignore --words "function export"`;
  - `unicorn find installer/frontend/node_modules -name "*.js"`.
- Supuesto: `installer/frontend/node_modules` existe (si no, `npm ci` del paso de verificación lo crea; se pregunta antes porque descarga).
- Build de release (`out/` de `unicorn_build.ps1 --core`), con el daemon ya cargado, 3 corridas por caso y la mediana.

## Tareas

- [x] Medir los dos casos con los tres valores; anotar el tiempo, si se cortó (`output cut at …`) y si cambió lo de alta relevancia.
- [x] Ajustar el valor por defecto y su test si lo hay: 15.000 (`Run::default`, `defaults_without_files`).
- [x] Anotar la decisión en `.litespec/docs/cli.md` (valor por defecto de `[run]`), también en `README.md`, `README.ES.md` y el ejemplo de `config.rs`.

## Aceptación

- La tabla existe y la decisión sigue el criterio. Si la medición tarda más de ~1 minuto en total, se le pregunta al usuario antes de correrla.
- `cargo test -p unicorn-core config` pasa.

## Medición (2026-12-07)

Diferencias con lo planeado: un `rg` tardó ~23 s en frío, así que el usuario eligió la versión corta (una corrida por valor del `rg`, tres del `find`). Se usó `out/unicorn.exe` (build de release previa; `run.max_lines` no cambió desde entonces) y un `.unicorn/unicorn.toml` temporal dentro de `node_modules`, que se borró al terminar. Script: `medir.ps1` en el scratchpad de la sesión.

| `max_lines` | `rg -n function` (todo `node_modules`, sin `.gitignore`) | `find -name "*.js"` |
|---|---|---|
| 5000 | 2,9 s (en frío: 18,7 s) | 50 ms |
| 10.000 | 4,3 s | 75 ms |
| 20.000 | 3,6 s y 4,5 s (dos corridas) | 45 ms |

- El `rg` se corta (`output cut at …`) con los tres valores: la salida pasa las 20.000 líneas.
- El primer resultado (`lightningcss/node/ast.d.ts` `Function`) y lo que recibe el agente (~610 tokens) son iguales con los tres.
- El `find` no llega a 5000 líneas: no dice nada del límite.
- Lectura: con la caché caliente, 10.000 o 20.000 cuestan ~+1 a +1,5 s (+25 a +55 %) en este caso extremo; el ruido entre corridas es del mismo orden. Según el criterio (menos de ~30 %), queda en 5000, pero la medición no separa bien 10.000 de 20.000 y en este caso tampoco muestra que la calidad mejore.

Decisión (usuario, 2026-12-07): **15.000** (primero 10.000; después subió a 15.000 porque más líneas son más archivos que compiten en el ranking). Se aparta del criterio (pedía menos de ~30 %): se acepta ~1 s más en búsquedas enormes para que entren más líneas al ranking. En búsquedas normales el límite no se alcanza.

Docs: cli.md — `[run] max_lines` vale 15.000 por defecto y es lo que se analiza antes de ordenar, no lo que recibe el agente.
