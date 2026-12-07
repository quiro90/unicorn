# 01 · Clasificar la salida

Requiere: —

## Resultado

En `unicorn-core` (`run/after.rs`, nuevo), una función pura que recibe el comando, el directorio de trabajo y la salida (stdout) y devuelve qué tipo de salida es:

| Tipo | Cómo se reconoce | Qué pasa después |
|---|---|---|
| `Small` | bajo el umbral de tokens (`total_tokens` de `unicorn.toml`) | nada |
| `Paths` | la mayoría de las líneas son rutas que existen o con forma de ruta (`found::parse_files`) | 02, 03 |
| `Hits` | la mayoría de las líneas son `archivo:línea:texto` (`rg`, `grep`, `Select-String`) | 02, 03 |
| `Other` | texto sin estructura reconocible, tablas, salidas mezcladas | nada |

## Decisiones locales

- «La mayoría» es un umbral fijo (por ejemplo, el 80 % de las líneas no vacías). Las líneas de encabezado que agrega el script (`== ruta`, `-- ruta no existe`) cuentan en contra: si son muchas, el tipo es `Other` y no se toca.
- El directorio de trabajo viene en el evento (`cwd`); sin él, las rutas relativas no se verifican y se exige la forma `archivo:línea` o la ruta absoluta.
- Salida con `interrupted`, binaria (bytes no UTF-8 en exceso) o imagen → `Other`.

## Tareas

- [ ] `run/after.rs` con `classify(command, cwd, stdout) -> Shape`.
- [ ] Tests con las salidas de ejemplo de la aceptación general (en carpetas temporales, sin estado real).

## Aceptación

- `cargo test -p unicorn-core after` pasa: cada ejemplo da el tipo esperado; la salida del script de opencode del explore da `Small` u `Other`.

Docs: pendiente (paso 07).
