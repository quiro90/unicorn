# 03 Regex natural

**Estado:** done (2026-12-01).

**Acuerdo (usuario, 2026-11-30):** "el regex… debe ser lo más similar a lo que la IA suele usar para que sea natural usarla".

**Resultado:** `--regex` se comporta como `rg -e`: misma sintaxis, mismas opciones habituales y sin sorpresas de shell.

## Contrato

- Sintaxis de `rg` (crate `regex`): `\b`, `\w`, `(?i)` y alternancia `|`. Flags habituales:
  - `-w`/`--word` (palabra completa);
  - `-i`/`--ignore-case`;
  - `-F`/`--fixed` (literal).
- **Ranking:** las coincidencias dentro de un identificador más largo (`xla` en `coopMatLoad`) quedan por debajo de las de palabra completa.
- **Cada resultado de regex** muestra la línea que coincide (como `rg -n`) con el formato corto del paso 01.
- **Windows:** la skill y el `--help` recomiendan comillas simples en PowerShell para patrones con `|`. Si es viable, también se acepta una alternancia repitiendo el flag (`--regex A --regex B`) para evitar `|`.

## Tareas

- [x] Flags `-w`, `-i` y `-F` en `search` y `read` (CLI y MCP).
- [x] Penalización de coincidencias dentro de identificadores.
- [x] `--regex` repetible (OR).
- [x] Tests con `xla`/`coopMatLoad` y con un patrón con `|`.

## Aceptación

- `unicorn search --regex xla -w` no trae `coopMatLoad` ni `cublasLtMatrixLayoutDestroy` en el corpus llama.cpp.
- Sin `-w`, esas coincidencias quedan por debajo de las de palabra completa.

## Hecho

- `-w`/`--word`, `-i`/`--ignore-case`, `-F`/`--fixed` en `search` y `read` (CLI y MCP), `--regex` repetible (alternativas), `^`/`$` por línea (`multi_line`).
- Coincidencia de palabra completa pesa 4 y dentro de un identificador 1 (`WHOLE_WORD_WEIGHT`).
- Test `regex_word_flag_skips_matches_inside_identifiers`.
- Arreglo tras la prueba del paso 07: `-w` usaba `\b…\b` y un patrón que termina en `\(` (`llama_decode\(`) nunca coincidía. Ahora usa `\b{start-half}`/`\b{end-half}`, como `rg -w`: solo exige que no haya una letra pegada afuera.
