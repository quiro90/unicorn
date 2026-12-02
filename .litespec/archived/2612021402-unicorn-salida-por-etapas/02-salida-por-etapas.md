# 02 Salida por etapas, omisiones y conteos

**Estado:** done (2026-12-02). Prerrequisito: 01 (las salidas crudas no pasan por acá).

**Resultado:** la IA ve primero lo más relevante con contenido breve, después las ubicaciones de menor relevancia, y una línea con lo que se omitió por no tener relación. Mensajes cortos al inicio de cada etapa; sin línea `STATUS:`.

## Contrato

### Etapas (`run/page.rs`)

- Búsqueda (`page::lines`):
  - `-- high relevance (K of M matches, F files):` y los bloques de hoy (`[n] ruta:A-B nombre` y el extracto de `analyze::excerpt`). Tope: `content_tokens` y `max_candidates` de `unicorn.toml`.
  - `-- low relevance:` y las líneas `ruta:línea:texto` en orden de relevancia (reemplaza `-- more:`).
  - `-- omitted N files with no relation to --words` (solo si N ≥ 2).
  - `-- N more matches in F files (narrow with -g, a path or --words)` si se cortó por tope.
  - Sin `--words`/`--weight` no se puede verificar relación: no hay omitidos y la etapa alta es simplemente la primera parte del orden.
- Archivos (`page::paths`), conteos y lectura (`content_plain`, `content_words`): el mismo estilo de cabeceras (`-- N files:`, `-- parts that answer:`, `-- other parts:`), un solo mensaje al inicio de cada etapa.
- Web (`run/web.rs`, salida de `read_url`/`search`): misma regla, sin `STATUS:`.
- Errores de la herramienta: `-- error (rg):` y su mensaje tal cual (hoy `page::error`).
- Vacío: `-- no results (rg)`.

### Relación y omisión (`run/analyze.rs`)

- Un archivo **tiene relación** si alguno de sus fragmentos o líneas contiene una palabra de `--words` **o uno de sus sinónimos** (`expand.rs`, los mismos que usa el motor), o cae en una zona/palabra de `--weight`, o (paso 03) tiene similitud semántica alta.
  - Hoy `Intent::coverage` no cuenta sinónimos: se agrega la versión con sinónimos para decidir la relación; la cobertura sin sinónimos se puede seguir usando para ordenar.
- **Sin relación** → se omite. Si los omitidos son 1, ese archivo va al final de la etapa baja.
- **Protección:** si se omitirían **todos**, no se omite ninguno (todo va a la etapa baja) y cuenta como búsqueda débil.
- El patrón de la herramienta no cuenta como relación (todo lo devuelto ya coincide con él).

### Strikes (`run/strikes.rs`, se preserva la lógica)

- Débil = la etapa alta quedó vacía (nada con relación) o la mejor cobertura de los 3 primeros < 0,5 (regla de hoy, ahora con sinónimos). Vacío = la herramienta no devolvió nada.
- Mensajes breves al final, solo cuando corresponden:
  - débil: `TRY: …` con nombres reales de los resultados (`suggest::suggestions`, como hoy);
  - 2 vacíos o 3 débiles seguidos: `STOP: no useful results in N searches; answer with what you have or change the approach`.
- No se muestra el contador `(n/3)` en cada salida.

### Conteos y salidas que no son archivos

- `rg -c`/`grep -c`/`--count-matches` (`Found::Counts`): cabecera con el total sumado (`-- 37 matches in 12 files:`), aunque la lista se corte.
- `Shape::Raw` (`-q`, `--json`, `--stats`, `--type-list`) y lo que no se pueda ubicar como archivo: se devuelve tal cual con tope, sin omitir nada.
- `find`/`ls`/`Get-ChildItem`: la cabecera tiene el total real aunque se corte la lista.

## Tareas

- [x] Cabeceras por etapa en `page.rs` (búsqueda, archivos, conteos, lectura) y en la salida web; quitar `status_line`.
- [x] Relación con sinónimos y `--weight` en `analyze.rs`; omisión con umbral 2 y protección.
- [x] Mensajes de strike breves (`TRY`, `STOP`) sin contador por salida.
- [x] Total sumado en conteos; salida cruda para lo que no son archivos.
- [x] Tests en `page.rs`/`analyze.rs`/`tests_tools.rs`: 0, 1, 2 y todos sin relación; sinónimo cuenta como relación; `-c` con total; `--json` tal cual.
- [x] Ajustar tests de `crates/unicorn-cli/tests/cli.rs` y `crates/unicorn-core/tests/web_sources.rs` que esperen `STATUS:`.

## Aceptación

- Con el fixture `tests/fixtures/basic`: `unicorn rg -n fn src --words "opacity"` muestra `-- high relevance` con el fragmento de opacity primero; los archivos sin opacity ni sinónimos aparecen en `-- omitted N files` si son 2 o más.
- `unicorn rg -c fn src` muestra el total sumado.
- Primer acierto sin agentes (`unicorn admin eval … --no-index` y `bench/volume.py --familiar`) no peor que [bench-dev/v0.2.1.md](../../docs/bench-dev/v0.2.1.md).

## Hecho

- `run/page.rs` reescrito por etapas: `-- high relevance (K of N matches in F files):`, `-- low relevance:`, pie con `-- omitted N files with no relation to --words|--weight|--words/--weight` (`omitted_line`), `-- N more matches…`, `TRY:` y `STOP: no useful results in N searches; answer with what you have or change the approach` (`strikes_foot`, `stop_line`). `-- no results (engine)`, `-- error (engine):`. Sin `status_line`; `Status::as_str` borrado.
- Archivos `-- N files (engine):`; conteos `-- T matches in F files (engine):` con total sumado (`mod.rs`, `rank_files`). Lectura con `--words`: `-- high relevance (N parts of ARCHIVO):`, `-- low relevance:`, partes sin relación omitidas desde 2; si nada responde, `-- no part of ARCHIVO answers --words; content as is:`.
- Web (`run/web.rs`): `-- título — URL (web):`; búsqueda `-- high relevance (N of M results read, fuentes):` y `-- low relevance:`; `-- no results (…)`; `-- downloaded: …`; errores `-- error (…)`; `STOP` compartido (`page::stop_line`).
- `run/analyze.rs`: `Intent` con `WordForms` (palabra + sinónimos de `expand::Synonyms::alternatives` + raíces `expand::stem_keys`); `coverage` cuenta sinónimos y raíces; `relates`; `Unit::related`; orden con relación primero; `unrelated_files` con `OMIT_FROM = 2` y la protección "nada con relación"; `RankedLines::{omitted_files, nothing_related}`.
- Arreglo encontrado en el camino: las rutas del motor se cruzaban con `key(…, "")`; si el proceso no corría en `cwd` (tests con `execute_in`), ninguna línea encontraba su fragmento. Ahora `key(…, cwd)`.
- `bench/volume.py::rank` reconoce `-- low relevance` como inicio de la etapa baja (antes solo `-- more`).

Checks: `cargo test --workspace` 246 ok (incluye `files_with_no_relation_are_omitted_from_two`: 3 omitidos, 1 al final, sinónimo `delete`↔`remove` cuenta, todo sin relación no omite y da `TRY`; `counts_show_the_total_and_raw_output_stays`; `relation_uses_synonyms_roots_and_weight`; `omission_starts_at_two_and_never_empties_everything`), clippy `-D warnings` con y sin `--no-default-features`, fmt.

Medición sin agentes (`bench/volume.py`, binario léxico de `target/release`, CSV `bench/v0.2.1/stages-*.csv`): llama.cpp 44/58 (= v0.2.1); repo desconocido 12/18 (= el código previo a este cambio: el 14/18 de `new-unicorn.csv` es anterior al arreglo de identificadores enteros de `--words`, y una variante con el orden y la omisión apagados también da 12/18); sin sesgo `rg` 5/9 =, `rg --words` 5/9 =, solo palabras 4/9 → **5/9**. Salida: mediana ~2.500 caracteres (~1.040 tokens), dentro del tope.

Docs: cli.md — salida por etapas sin `STATUS:`; relación = palabra, sinónimo o raíz de `--words`, `--weight` o similitud alta; omisión desde 2 archivos sin relación, nunca todos; conteos con total.
