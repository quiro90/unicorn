# 04 Herramientas que faltan

**Resultado:** `unicorn fd`, `unicorn tree`, `unicorn git grep` y `unicorn findstr` corren la herramienta real y rankean su salida como las de su familia, y el hook las capta.

## Decisiones

| Herramienta | Familia (`run/tool.rs` `Family`) | Shell en `wrap.rs` | Nota |
|---|---|---|---|
| `fd` / `fdfind` | listado, como `find` | `ANY` | salida: una ruta por línea |
| `tree` | listado, como `ls` | solo `Posix` | `tree` de Windows (`tree.com`) es otro formato: queda fuera |
| `git grep` | búsqueda, como `grep` (`archivo:línea:texto` con `-n`) | `ANY` | solo el subcomando `grep`; `git` con otro subcomando no se toca |
| `findstr` | búsqueda, como `grep` | solo `PowerShell` y `Unknown` (`NOT_POSIX`) | `/N`, `/S`, `/I`; formato `archivo:línea:texto` |

- **`wc` queda fuera:** su salida es un número y no hay nada que ordenar. Envolverla no gana nada (descartado al detallar el spec).
- **Si la herramienta no está instalada:** el mismo error que hoy con `rg` ausente, y el agente sigue.
- Flags que escriben o ejecutan (`fd -x`/`--exec`, `fd -X`) → `tool::is_direct` (corre tal cual).

## Tareas

- [x] `crates/unicorn-core/src/run/tool.rs`:
  - `Tool` nuevos, `recognize`, `name`
  - flags con valor (como `FIND_VALUE_FLAGS`)
  - `is_direct` para `fd -x/-X`
- [x] `git grep`: reconocer `git` + `grep` como un solo comando (mirar `run/split.rs` / `reserved`).
- [x] Lectura de la salida en la familia correspondiente, con un test por herramienta. Usar fixtures de texto, sin depender de que el binario exista.
- [x] `run::COMMANDS` y listas de `wrap.rs` (`ANY`, `POSIX_ONLY`, `POWERSHELL_ONLY`).
- [x] Tests de `wraps`/`rewrite` para cada una, incluidos `git log` → nada y `fd -x rm` → nada.
- [x] Docs: `.litespec/docs/cli.md` (superficie) y `.litespec/docs/hook.md` (lista blanca).

## Aceptación

- `unicorn fd decode src` y `unicorn git grep -n decode` dan la salida por etapas (alta relevancia, baja relevancia, omitido).
- El hook reescribe `fd decode` y `git grep -n x` en bash, y `findstr /S /N x *.rs` en PowerShell.
- `git status` y `tree` en PowerShell: sin salida del hook.

## Hecho

- `Tool::{Fd, Tree, GitGrep, Findstr}` en `run/tool.rs`. `tool::join_subcommand` está en `execute_in_measured` y en `wraps`.
- `real.rs`: `program()` (fd/fdfind, git, findstr con `locate_any`) y `listing_flags()`. `parse_findstr` lee las rutas de Windows (`C:` al principio) y, si hay un solo archivo, la salida sin nombre. Sin el programa no hay respaldo: devuelve el error `is not installed`.
- **Ajuste:** en Git Bash, `findstr /S` llega roto (MSYS convierte `/S` en `S:/`), así que no se envuelve en `Posix`. Pasa lo mismo con el comando original.
- Skill: lista de herramientas con `git grep`, `fd`, `tree` y `findstr`. El regex del test admite `git grep`. `USAGE` de `main.rs` al día.
- **Checks (2026-12-05):**
  - `cargo test -p unicorn-core --lib -- run::wrap run::real run::args`: 16 ok, incluye `git_grep_runs_as_a_search` con el git real.
  - `cargo test -p unicorn-cli --bin unicorn`: 20 ok.
  - A mano, `unicorn git grep -n join_subcommand` (bash) y `unicorn findstr /S /N join_subcommand "crates\*.rs"` (PowerShell) devuelven la salida por etapas.
  - `fd` no está instalado en esta PC: da el error esperado y queda sin probar con el programa real.
- **Pendiente:** el test de tokens de la guía falla (462 > 450) por la línea de herramientas que se agregó. Se resuelve en 01.

Docs: cli — `git grep`, `findstr`, `fd` y `tree` en la superficie, con los flags agregados y sin respaldo interno; hook — nombres por shell.
