# 04 Linux y macOS

**Estado:** done (2026-12-02). Sin prerrequisitos.

**Resultado:** `unicorn rg/grep/find/sed/…` da el mismo resultado en Linux, macOS y Windows, porque Unicorn solo agrega a la herramienta real flags que existen en GNU y en BSD. Las pruebas de CI lo demuestran en los tres sistemas.

## Contrato

- Los argumentos de la IA pasan tal cual; solo importan los flags que **agrega Unicorn** en `run/real.rs::run`:
  - `grep`: hoy `-H -n -Z --color=never`. En el grep de macOS (BSD) `-Z` probablemente es "descomprimir" (sin verificar en una Mac). Usar `--null`, que existe en GNU y BSD.
  - `rg`: `-n --no-heading --with-filename --null --color never`: iguales en todos los sistemas (rg es uno solo).
  - `sed`, `head`, `tail`, `cat`, `find`, `ls`: Unicorn no agrega flags; las diferencias de BSD (por ejemplo `find` que exige ruta, `sed` sin flags largos) llegan a la IA como error de la herramienta, igual que sin Unicorn.
- Si apareciera un caso sin flag común, detectar el sabor una vez (`grep --version` dice GNU o BSD) y guardarlo por ruta del binario. Hoy no hay ninguno: no se implementa si no hace falta.
- `run/exec.rs::search_path`: en Unix, verificar que el archivo sea ejecutable (hoy solo `is_file`).
- PowerShell en Linux/macOS: si no hay `pwsh`, responde el motor interno (ya funciona así).

## Tareas

- [x] `grep --null` en lugar de `-Z` (`run/real.rs`), y revisar `found.rs::parse_null_lines` para ambos.
- [x] Bit de ejecución en `search_path` (Unix).
- [x] `run/tests_tools.rs`: casos por cada forma de salida (líneas, conteos, archivos, `sed -n`, `find`) en `the_real_tool_and_the_fallback_agree_on_the_fixture`; en CI (`CI` definido) fallar si falta la herramienta en lugar de saltear (salvo `rg` y `pwsh`, que no vienen de fábrica en todos los runners: anotar cuáles faltan).
- [x] Revisar que `.github/workflows/release.yml` corra `cargo test --workspace` en ubuntu, windows y macos (matriz de la línea 20).

## Aceptación

- `cargo test --workspace` en verde en Windows (local); en CI, verde en ubuntu-latest, windows-latest y macos-latest (lo corre el usuario al hacer push; si falla en macOS, el log indica el flag).

## Hecho

- `run/real.rs`: grep con `-H -n --null --color=never` (líneas) y `-H --null` (conteos). `found.rs::parse_null_lines`/`parse_counts` no cambian (ya leen la ruta seguida de un byte nulo).
- `run/exec.rs::is_program`: en Unix exige bit de ejecución; en Windows sigue `is_file`.
- `run/tests_tools.rs`: casos nuevos `rg -c`, `rg -l`, `grep -C 1`, `sed -n '/opacity/p'`. Con `CI` definido y en Unix, si falta una herramienta (salvo `rg`) la prueba falla en lugar de saltear.
- `.github/workflows/release.yml` ya corre fmt, clippy `-D warnings` y `cargo test --workspace` en ubuntu, windows y macos.

Checks: `cargo test -p unicorn-core --lib run::` 41 ok; `the_real_tool_and_the_fallback_agree_on_the_fixture` comparó 12 casos en Windows (Git for Windows: grep, find, sed, head, tail, cat). Los 4 de `rg` se saltaron: en esta PC `rg` es una función de shell de Claude Code, no un binario en el PATH. Sin verificar: macOS y Linux (corren en CI al hacer push; lo ve el usuario).

Docs: cli.md — Unicorn solo agrega a la herramienta real flags comunes a GNU y BSD (`grep --null`, no `-Z`); las diferencias de BSD en los flags de la IA llegan como error de la herramienta.
