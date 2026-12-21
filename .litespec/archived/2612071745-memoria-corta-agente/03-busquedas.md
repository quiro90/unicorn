# 03 · Las búsquedas bajan lo ya entregado

**Resultado:** en `unicorn rg/grep/find/fd/ls/tree/Get-ChildItem/Select-String/findstr…` (salidas `Found::Files`, `Found::Lines`, `Found::Counts`), lo que este agente ya recibió en la ventana va al final y la página lo nombra en una línea. Las lecturas (`Found::Content`) no cambian.

Requiere de 02: `Recent::load`, `shown_at`, `remember`, `save`.

## Diseño

- En `run/mod.rs` (`local`, antes de armar `Paging`): cargar `Recent` una vez por búsqueda (no en `after_run`; el `post-tool` lo maneja el paso 04).
- **Ranking:** después de `rank_files` / `analyze::rank_lines`, mover al final, en su orden, las unidades cuya ruta tiene `shown_at`. Así la etapa alta y la de baja relevancia se llenan primero con lo nuevo y el corte por presupuesto se come lo repetido.
- **Línea** (nuevo, `run/page.rs`), en inglés, después del encabezado: `-- already shown 40 s ago: a.rs, b.rs, c.rs (+5)`. Como mucho 5 nombres; la edad es la de la entrega más reciente.
- **Nada nuevo:** si todo lo encontrado ya se entregó, la página sale como siempre, con `-- no other results than those shown 40 s ago; change the pattern or the folder`.
- **Anotar:** al terminar, `remember` con las rutas que quedaron a la vista en la página (las de la etapa alta y la de baja relevancia que se imprimieron, no las omitidas ni las agrupadas como `-- N more`).
- La línea no cuenta como resultado para los strikes.

## Tareas

- [x] Carga y anotación en `local`; reordenamiento en `Paging::files`, `Paging::lines` y `Paging::counts`.
- [x] Línea `already shown` y aviso de «nada nuevo» en `page.rs`.
- [x] Tests con identidad y reloj inyectados (`UNICORN_HOME` temporal, carpeta de prueba con ~40 archivos `.rs`):
  - dos `find -name "*.rs"` seguidos: la segunda empieza por archivos que la primera no mostró y trae la línea;
  - otra identidad o fuera de la ventana: igual a la primera;
  - todo ya entregado: el aviso de nada nuevo;
  - `rg` con `--words`: lo ya visto queda abajo aunque puntúe más;
  - `cat` de un archivo entregado: sin cambios.
- [x] Actualizar los tests de `crates/unicorn-cli/tests/cli.rs` que corran la misma búsqueda dos veces, si alguno depende del orden.

## Aceptación

- Tests anteriores y nuevos verdes (`cargo test -p unicorn-core run` y `cargo test -p unicorn-cli`).
- Salida de la primera búsqueda idéntica a la de hoy (sin línea nueva).

## Evidencia

- `run/mod.rs`: `local` carga `Recent` solo si la salida no es `Found::Content` (las lecturas no pagan la identidad), `demote` reordena en `Paging::files`, `Paging::lines` (sobre `ranked.units`) y `Paging::counts`, y al final se anotan lo mostrado y lo sugerido en una sola escritura. `page::lines` y `page::paths` devuelven qué quedó a la vista.
- Línea final: `-- N files already shown 40 s ago, now last: a, b, c (+N)` (3 nombres: con 5 nombres largos la línea gastaba ~80 tokens). Nada nuevo: `-- no other results than those shown …; change the pattern, the folder or --words`.
- Tests: `run::tests::what_the_agent_already_got_goes_last_in_order` (orden, línea, nada nuevo, sin recuerdo) y en `cli.rs`: `a_repeated_search_shows_first_what_the_agent_did_not_see`, `when_everything_was_shown_it_says_there_is_nothing_new_and_reads_are_untouched`, `the_window_comes_from_unicorn_toml`. `Home::run_in` da una sesión distinta por llamada y `run_as` la fija. Verdes.
- Prueba manual con el binario de depuración (300 archivos, cinco `find` seguidos como el mismo agente): cada repetición pagina hacia lo no visto (`module_000`, `056`, `112`, `168`, `224` al tope); otro agente recibe la página de siempre.
- El caso «`rg` con `--words`» se cubre con el test de `demote`, que es el mismo camino para `ranked.units`.

Estado: done.

Docs: memoria/cli — las búsquedas (no las lecturas) bajan al final lo ya visto por el agente y empiezan con `-- N files already shown …`; `run::demote`.
