# 01 Rust: el patrón de una búsqueda se lee en un solo lugar

Estado: done · Requiere: —

## Resultado

Qué patrón escribió la IA en `rg`, `grep`, `git grep`, `Select-String` y `findstr` lo decide una sola función, junto al parser de la herramienta. La usan el ranking (`Intent`), el armado con `--words`, el motor interno, su alcance (`search_scope`) y el parser de salida de `findstr`. Para la IA cambian solo los casos que hoy están mal (tabla de aceptación).

## Hallazgos (árbol del 2026-12-09)

Hoy la misma pregunta («¿dónde está el patrón?») se contesta en cinco lugares:

1. **`run/mod.rs::patterns`** (162-199). Rg/Grep/GitGrep: valores de `-e`/`--regexp`; si no hay, el primer posicional. Select-String: valor de `-pattern` **sin** `split_ps_list`; si no, primer posicional. Findstr: valor de `/c`; si no, primer posicional. **No mira `--files` ni `-f`/`--file`.** Sin test directo.
2. **`run/mod.rs::words_search`** (208-222). Su propio `has_pattern`: Select-String `-pattern`; el resto `-e`/`--regexp`/`-f`/`--file`. Y `first_is_pattern`: el primer posicional es patrón salvo que sea una ruta que existe (regla propia de `--words`, se conserva).
3. **`run/builtin/search.rs::rg_grep_spec`** (85-160) y **`select_string_spec`** (145-185). La lectura completa: `-e` acumula; `--files` (rg) deja sin patrón; Select-String parte `-Pattern` y los posicionales con `split_ps_list`. **Tampoco conoce `-f`:** lo anota como ignorado y toma el primer posicional como patrón.
4. **`run/builtin/search.rs::single_pattern`** (436-448). Corta antes si hay `-f`/`--file` (parche local del punto 3) y después llama a `search_spec`.
5. **`run/real.rs::parse_findstr`** (352-356). Con `/c` todos los posicionales son archivos; si no, salta el primero. Es la regla de `/c` de `patterns`, escrita otra vez.

Además, `search_spec` falla en Select-String sin `-Path` («Unicorn does not read from a pipe»), así que `single_pattern` devuelve `None` en ese caso aunque el patrón sea claro.

**Consecuencias verificadas leyendo el código** (`RG_VALUE_FLAGS` en `tool.rs:297` incluye `-f`/`--file`, así que su valor no es posicional):

- `unicorn rg --files src`: `patterns` = `["src"]` → `Intent.pattern = ["src"]`. Sin `--words`, `memory_relates` (`run/mod.rs:437`) acepta como relacionado cualquier candidato con `src` en la ruta, y `rank_paths` ordena por `src`.
- `unicorn rg -f pats.txt src`: `patterns` = `["src"]` (mismo efecto). `search_scope` → `search_spec` toma `src` como patrón y deja las raíces en `.`: `real::with_opaque` recorre todo el proyecto buscando documentos en vez de solo `src`. Si corre el motor interno, busca la palabra `src`.

**Cambio que hoy obliga a tocar todo junto:** soportar un flag nuevo que mueve el patrón (por ejemplo `rg --pre`, `grep --file=`, `findstr /g:archivo`) exige editar `patterns`, `words_search`, `rg_grep_spec` y, según el caso, `single_pattern` y `parse_findstr`. Si se olvida uno, ranking y ejecución leen patrones distintos y nada falla visiblemente.

## Decisiones

- **Nuevo en `run/builtin/search.rs`:** una función pública que clasifica de dónde sale el patrón, sin tocar el disco ni fallar por rutas faltantes. Firma propuesta (ajustable al aplicar si se lee mejor):

  ```rust
  pub enum Written {
      /// `-e`, `--regexp`, `-Pattern` (partido con `split_ps_list`) o `/c:`: todos los posicionales son rutas.
      Flags(Vec<String>),
      /// El primer posicional es el patrón (Select-String: partido con `split_ps_list`).
      Positional(Vec<String>),
      /// `-f`/`--file` (rg, grep, git grep) o `/g:` (findstr): el patrón está en un archivo; los posicionales son rutas.
      File,
      /// `rg --files`, o no escribió ninguno.
      Absent,
  }
  pub fn written(tool: Tool, parsed: &[Arg]) -> Written
  ```

  Cubre `Rg`, `Grep`, `GitGrep`, `SelectString` y `Findstr`. Para otras herramientas devuelve `Absent`.
- **Consumidores:**
  - `run/mod.rs::patterns`: para esas cinco herramientas, `Flags(v)`/`Positional(v)` → `v`; `File`/`Absent` → `[]`. Find, GetChildItem, Fd y Tree siguen como están (sus valores no son un patrón de contenido y no tienen otra lectura).
  - `run/mod.rs::words_search`: `Flags`/`File` → ya hay patrón (`None`); `Absent` por `--files` → `None` (un listado no lleva `-e`; el ranking por `--words` sigue por `Intent`); `Positional` → se conserva la regla de la ruta existente.
  - `rg_grep_spec` / `select_string_spec`: toman patrones y rutas de `written`. Con `File`: todos los posicionales son rutas (arregla `search_scope`) y `search_spec` termina con `bail!("{tool}: -f is only read by the real tool")`. Motivo: `search_spec` no tiene `cwd` para leer el archivo, y el motor interno solo corre como respaldo o para documentos; hoy busca una palabra equivocada, un error claro es mejor.
  - `single_pattern`: desaparece el chequeo propio de `-f`; usa `written` (exige exactamente un patrón) y mantiene sus exclusiones (`-v`, `-l`, `-L`, `-c`, `--files`) y la sensibilidad a mayúsculas, que sí necesitan `search_spec`.
  - `real.rs::parse_findstr`: salta el primer posicional solo si `written` es `Positional`.
- **No se unifica** `after/topic.rs::command_patterns` (ver spec.md, fuera de alcance).

## Tareas

- [x] `builtin/search.rs`: `Written` + `written` (nuevo), exportado en `builtin/mod.rs` junto a `single_pattern`.
- [x] `rg_grep_spec` y `select_string_spec` leen patrón y rutas de `written`; `-f` deja de anotarse como ignorado y pasa al `bail!` del caso `File`.
- [x] `single_pattern` sin su chequeo de `-f`.
- [x] `run/mod.rs::patterns` y `words_search` usan `written`; borrar sus lecturas propias de `-e`, `--regexp`, `-pattern`, `/c`, `-f`.
- [x] `real.rs::parse_findstr` usa `written`.
- [x] Test nuevo `patterns_follow_the_tool_parser` (en `run/mod.rs` tests o `tests_tools.rs`) con la tabla de abajo.
- [x] Test nuevo de `search_scope`: `rg -f pats.txt src` tiene raíz `src`.
- [x] Docs: `busqueda.md` (si nombra `words_search`/`single_pattern` como dueños de la regla, que diga que la fuente es `builtin::written`).

## Aceptación

Tabla (comando → `patterns` / `words_search` con `--words "page bytes"` / patrones y rutas del motor interno):

| Comando | `patterns` | `words_search` | Motor interno |
|---|---|---|---|
| `rg -e a -e b src` | `[a, b]` | `None` | `[a, b]` / `[src]` |
| `rg decode src` | `[decode]` | `None` | `[decode]` / `[src]` |
| `rg src` (src existe) | `[src]` | arma `-i -e page …  src` | `[src]` / `.` |
| `rg --files src` | `[]` (**hoy `[src]`**) | `None` (**hoy arma `-e`**) | sin patrón / `[src]` |
| `rg -f pats.txt src` | `[]` (**hoy `[src]`**) | `None` | error claro / raíz `[src]` (**hoy `src` es patrón y raíz `.`**) |
| `grep -r -e x .` | `[x]` | `None` | `[x]` / `[.]` |
| `git grep x` | `[x]` | — | — |
| `Select-String -Pattern 'a,b' -Path f` | `[a, b]` (hoy `["a,b"]`) | `None` | `[a, b]` / `[f]` |
| `Select-String foo f.txt` | `[foo]` | `None` | `[foo]` / `[f.txt]` |
| `findstr /c:"fn decode" a.rs` | `[fn decode]` | — | `parse_findstr` no salta posicionales |
| `findstr decode a.rs` | `[decode]` | — | `parse_findstr` salta `decode` |

- Requeridos: el test nuevo con esa tabla; siguen pasando `words_alone_build_the_pattern`, `words_without_spaces_are_split_into_the_pattern`, `the_single_pattern_follows_the_tool_case_rules`, los de `real.rs` (findstr y `git grep`) y `tests_tools.rs`.
- Check focalizado: `cargo test -p unicorn-core run::` y `cargo clippy -p unicorn-core --all-targets -- -D warnings`.
- Grep de cierre: en `run/mod.rs` no quedan `"-e"`, `"--regexp"`, `"-pattern"`, `"/c"` ni `"--file"`; en `real.rs` no queda `args::has(parsed, &["/c"])`.
- Riesgo a revisar (`review:`): `Intent::new` con `["a", "b"]` en vez de `["a,b"]` en Select-String; `pattern_words` ya parte por no-palabra, el ranking debería quedar igual. Confirmarlo con el test de Select-String de `tests_tools.rs`.

## Resultado de checks

- Hecho el 2026-12-09:
  - `cargo test -p unicorn-core run::`: 130 ok, con los tres tests nuevos.
  - `cargo clippy -p unicorn-core --all-targets -- -D warnings`: ok.
- **Tests nuevos en `run/mod.rs`:**
  - `patterns_follow_the_tool_parser`: la tabla, más `findstr /g:`;
  - `a_patterns_file_keeps_the_paths_as_the_scope`: `-f` y `--files` dejan `src` como raíz;
  - `a_listing_or_patterns_file_does_not_get_words_as_pattern`.
- **Desvío acordado:** el error de `-f` no lo da `search_spec` sino `search_in`. `search_spec` marca `from_file` y `search_scope` sigue devolviendo las rutas como alcance; si el error saliera en `search_spec`, `search_scope` daría `None` y se perdería el alcance correcto.
- **Greps:** en `run/mod.rs` quedan dos `"-e"`, los dos legítimos:
  - el patrón que `words_search` escribe para la herramienta;
  - el script de `sed` en `shortcut`, que no es una búsqueda.

  En `real.rs` ya no está `args::has(parsed, &["/c"])`.

Docs: busqueda. `run/builtin/search.rs::written` es la única lectura de dónde está el patrón en rg, grep, git grep, Select-String y findstr. La usan `run::patterns`, `words_search`, `search_spec`/`search_scope` y `parse_findstr`. Con `-f`, el alcance son las rutas y el motor interno da un error.
