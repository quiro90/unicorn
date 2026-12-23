# Revisión general: seguridad del hook, código y documentación

Estado del cambio: **done**: archivado el 2026-12-23 a pedido del usuario («SI hay spec lo archivas»), en la versión 0.5.21.

## Pedido y acuerdo (2026-12-23)

Revisión general del código (SOLID, código limpio, arquitectura, duplicación y facilidad de lectura), de que la documentación coincida con el código (manda el código; ante dudas se pregunta) y de que el README diga la verdad y el producto no tenga fallos graves de seguridad. Sin sobrecomplejizar; reducir código solo si aplica.

Al empezar no estaba autorizado archivar, commitear, publicar, cambiar la versión ni descargar nada. Después el usuario pidió archivar y subir la versión; el commit y la publicación los hace él.

## Hallazgos

Medido sobre `5648857`: base verde (452 tests de Rust, Go y frontend), salvo dos tests de `npm/` que fallan con el `tar` de Git Bash. La duplicación textual del código que no es de tests es casi nula, así que no se reescribe nada grande.

| # | Hallazgo | Gravedad |
|---|---|---|
| H1 | El hook reescribía como «lectura simple» líneas que ejecutan otra cosa: `$( )`, comillas invertidas dentro de comillas dobles, `( )` de PowerShell, `\;` en PowerShell, `$'…'`, comentarios, comillas tipográficas y redirecciones pegadas a `cd`. En Codex la reescritura sale con `allow`: corrían sin pedir permiso | grave |
| H2 | `ps_quote` no escapaba las comillas tipográficas, que PowerShell trata como comillas simples: un patrón de `Select-String` podía ejecutar código | grave |
| H3 | `git grep --open…` (abreviatura de `--open-files-in-pager`, que ejecuta un programa) contaba como lectura | media |
| H4 | Una entrada vacía o relativa del `PATH` podía ejecutar un programa de la carpeta del proyecto | media |
| H5 | El comando que propone el hook al negar una búsqueda perdía las `\` en bash; el de la salida guardada se rompía con un `'` en la ruta | media |
| H6 | `stderr` que no es UTF-8 se descartaba entero: se perdía el motivo de un error | media |
| H7 | `cargo test` escribía `strikes.json` en el `~/.unicorn` real | media |
| H8 | `prepare.mjs` y sus tests fallan con el `tar` de Git Bash (`C:` como host remoto) | baja |
| H9 | `analyze::build_units` rearmaba el fragmento entero por cada coincidencia, aunque ya existiera | rendimiento |
| H10 | README: Rust 1.85+ (es 1.93+), estadísticas «solo números» (guardan la carpeta y hashes), red sin mencionar la descarga de versiones, y «herramienta real» sin mencionar el motor interno ni las salidas guardadas | documentación |

## Decisiones

- **Un solo analizador de la línea** (`run/split.rs`) según la shell: antes había dos lecturas de comillas que no coincidían entre sí ni con la shell. Ante la duda no se reescribe. El hook adapta menos comandos a propósito.
- Los cambios de comportamiento van con su test. Las limpiezas no cambian la salida y las cubren los tests que ya hay.
- Fuera de alcance: `context.rs`, `retrieve.rs` y `score.rs` (largos pero legibles, y sin una medición vigente que detecte un cambio de ranking), la duplicación entre `unicorn_build.ps1` y `.sh` y entre las plantillas de Pi y OpenClaw (compartirla agrega maquinaria), los `*.fixture` y los bindings de Wails.

## Pasos

| Paso | Estado |
|---|---|
| 01 Hook y PowerShell: H1, H2, H3 | done |
| 02 Ejecución, comillas, tests y npm: H4–H8 | done |
| 03 Limpieza y rendimiento: H9, funciones largas y reglas repetidas | done |
| 04 README y documentación: H10 | done |

## Aceptación

- La verificación completa de [AGENTS.md](../../../AGENTS.md#verification) en verde, con `npm/` incluido desde Git Bash.
- Los ataques de H1–H3 repetidos contra el binario recompilado: ninguno se reescribe ni ejecuta nada, y las lecturas comunes se siguen reescribiendo.

## Resultado

- Verificado: los ataques de H1–H3, y además las listas con coma de PowerShell y los flags agrupados de `tree` (`-Lo`), quedan sin reescribir. 27 comandos dan la misma salida que la 0.5.20 después de la limpieza.
- Sin medir: la mejora de H9 en release.
- Sin comprobar: compilar con Rust 1.93 (el mínimo sale de los metadatos de las dependencias) y `tree` y `fd` reales, que no están en el equipo de desarrollo.
- Decidido por el usuario: los topes de 20 s y 15.000 líneas se mantienen, también para lo que no es lectura.
