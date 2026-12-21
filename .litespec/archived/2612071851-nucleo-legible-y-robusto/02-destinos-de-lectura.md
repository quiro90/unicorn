# 02 · Destinos de lectura con una sola interpretación

**Resultado.** Lo que la memoria de archivos registra como abierto sale de la misma interpretación que usa la ejecución. `head -n 10 informe.txt` registra solo `informe.txt`, aunque exista un archivo llamado `10`. Los atajos `ARCHIVO:A-B`, `ARCHIVO:A` y `ARCHIVO#nombre` se separan en una sola función.

**Punto de partida.**
- `read_targets` ([run/mod.rs:108](../../../crates/unicorn-core/src/run/mod.rs)) vuelve a recorrer `argv`: toma como archivo cualquier valor que no empiece por `-` (también el `10` de `-n 10`) y separa `:línea`/`#nombre` a mano.
- La ejecución ya resuelve archivos, opciones y valores con `args::parse` + `builtin::read_slices` ([read.rs:43](../../../crates/unicorn-core/src/run/builtin/read.rs)); `names_opaque` ([real.rs:184](../../../crates/unicorn-core/src/run/real.rs)) también la usa.
- El parseo de `ARCHIVO:A-B`/`#nombre` está tres veces: `shortcut` ([run/mod.rs:706](../../../crates/unicorn-core/src/run/mod.rs)), `read_targets` y `existing` ([history.rs:521](../../../crates/unicorn-core/src/memory/history.rs)), con criterios distintos para la unidad de Windows (`C:\…`).

**Decisiones.**
- Función nueva `split_target(token) -> (path, Option<Target>)` en `run/builtin/read.rs`, con `Target::Lines(a, b)` y `Target::Symbol(name)`. La usan `shortcut`, la lista de abiertos y `history::existing`. Una sola regla para `C:\`: los dos puntos solo cuentan si lo que sigue son dígitos o `A-B`.
- `read_targets` deja de parsear `argv`: `args::parse` → `read_slices` → `split_target` de cada `path` → filtra los que son archivo. Queda como una función corta junto a la ejecución o desaparece si la ejecución devuelve las rutas.
- `query_fingerprint` se revisa en el mismo paso: si usa `rest` con el mismo filtro ad hoc, pasa a `args::positionals` del comando ya parseado. Sin cambiar qué entra en la huella salvo los valores de opciones (que hoy entran por error).

**Tareas**

- [x] `split_target` con tests de tabla (`a.rs`, `a.rs:12`, `a.rs:3-9`, `a.rs#Foo`, `C:\x\a.rs`, `C:\x\a.rs:4`).
- [x] `shortcut` y `history::existing` usan `split_target`; borrar sus parseos propios.
- [x] Abiertos derivados de `read_slices`; borrar el recorrido de `argv` de `read_targets`.
- [x] `query_fingerprint` sin el filtro manual de flags.

**Comprobaciones (requeridas).**
- Test: carpeta con `informe.txt` y `10`; `execute_in_measured(["head","-n","10","informe.txt"])` → `sample.opened == ["informe.txt"]`.
- Test: `cat a.rs:3-9` y `cat a.rs#Foo` → `opened == ["a.rs"]`.
- Los tests existentes de atajos de lectura y de `history` siguen pasando.

**Hecho (2026-12-07).** `split_target` + `Target` en `run/builtin/read.rs` (reexportado `pub(crate)` en `run`), usado por `shortcut`, `read_targets` y `history::existing`. `read_targets` sale de `tool.scan` + `read_slices`; `query_fingerprint` usa `args::positionals` (los valores de opciones ya no entran en la huella). Tests: `a_target_splits_lines_and_symbols_but_not_drive_letters`, `only_the_files_a_read_opens_count_as_opened`.
Docs: memoria — las lecturas se anotan con la misma interpretación que la ejecución.
