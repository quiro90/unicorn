# 04 `def` y `refs`

**Estado:** done (2026-12-01).

**Resultado:** las preguntas de flujo se resuelven sin encadenar `--regex "X\("`.

## Contrato

- `unicorn def <símbolo>`: dónde se define (ruta:línea + firma), con el formato corto del paso 01. Usa el ruteo `symbol` que ya existe.
- `unicorn refs <símbolo>`: dónde se usa o se llama, una línea por uso (`path:línea` + la línea), sin contar la definición. Se ordena por cercanía a `--near` si se da.
- Mismo presupuesto y paginación que `search` (`--offset`, `--max-chars`). MCP con las mismas operaciones.
- A decidir en la revisión: comandos propios o `search --def`/`--refs`. El acuerdo de `unicorn-agent-controls` fue un comando por intención (`search`, `files`, `read`).

## Tareas

- [ ] ~~Definición: reutilizar el ruteo `symbol` y `symbol.rs`.~~ (desvío, ver Hecho)
- [x] Referencias: coincidencia de palabra completa del identificador (paso 03), sin la definición, con ranking por archivo.
- [x] Tests en el fixture y en q05/q06 de llama.cpp.
- [x] `cli.md`, `--help` y skill (paso 06).

## Aceptación

- q06 (`n_gpu_layers`) se resuelve con `def` + `refs` + un `read`, sin búsquedas `--regex` encadenadas.
- Latencia comparable a `search` por nombre exacto.

## Hecho

- Comandos `def NOMBRE` y `refs NOMBRE` (CLI y herramientas MCP), sobre `search --regex`.
- Desvío: `def` **no** reutiliza la ruta `symbol`: el índice nombra mal las funciones de C++ que devuelven un struct. Usa un patrón de declaración independiente del lenguaje (`definition_pattern`). `refs` busca la palabra completa y quita los candidatos donde solo hay declaraciones.
- Test `def_finds_the_declaration_and_refs_the_uses`; verificado a mano en llama.cpp (`llama_model`, `setZoom`).
