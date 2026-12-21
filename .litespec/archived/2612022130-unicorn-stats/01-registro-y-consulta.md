# 01 Registro y métricas de consulta

**Estado:** done (2026-12-02).

**Resultado:** cada consulta local o web suma sus números al proyecto en `~/.unicorn/stats.json`, sin cambiar la salida y sin estar en el camino de la respuesta.

## Contrato

- Módulo nuevo `crates/unicorn-core/src/stats.rs`:
  - `project_root(cwd) -> PathBuf` (ver "Raíz de proyecto" en el spec).
  - `struct Sample { ms, files, parts, chars_out, chars_top_file }` con lo de una consulta.
  - `record(root, sample)`: lee `stats.json`, suma, escribe a `stats.json.tmp-<pid>` y renombra encima. Si la lectura no parsea o el renombrado falla, descarta la actualización sin tocar el archivo. Nunca devuelve error a la consulta.
  - Archivo en `index::user_dir()` (respeta `UNICORN_HOME` para las pruebas). Sin carpeta de usuario, no se registra nada.
- `run::execute_in` devuelve el texto y un `Sample` (función nueva; la actual sigue devolviendo solo el texto para no tocar a los demás llamadores).
  - `ms`: desde el inicio de `execute_in` hasta tener el texto armado.
  - `files`/`parts`: los de la etapa alta y baja que ya cuenta `run/page.rs`.
  - `chars_out`: largo del texto devuelto → tokens con `tokens::tokens_for`.
  - `chars_top_file`: tamaño del archivo del primer resultado de la etapa alta (ya leído o por `metadata`); 0 si no hay archivo (listas de `find`, web).
- Histograma de tiempo: 16 rangos fijos en escala logarítmica (≤1 ms … >30 s) para el p95 aproximado.
- Tokens evitados por consulta: `max(0, tokens(chars_top_file) − tokens(chars_out))`. Se suma **una vez por búsqueda** (paso 02 decide cuándo empieza una búsqueda; hasta entonces, por consulta).
- **CLI** (`unicorn-cli/src/main.rs`): imprime y vacía stdout, después `stats::record`.
- **MCP** (`unicorn-cli/src/mcp.rs`): responde y después `stats::record` en un hilo aparte.
- Variable `UNICORN_STATS=0` para desactivarlo (benchmarks y quien no lo quiera).

## Tareas

- [x] `stats.rs`: raíz de proyecto, formato, lectura/suma/escritura con temporal y renombrado.
- [x] `Sample` desde `run` (local y web) sin cambiar el texto de salida.
- [x] Llamadas desde CLI (después de imprimir) y MCP (hilo aparte, después de responder).
- [x] `UNICORN_STATS=0`.
- [x] Tests: suma de dos consultas; archivo corrupto → no se toca; el JSON no contiene texto de la consulta. La salida idéntica la cubren los tests de `run::` y del CLI, que no cambiaron.
- [ ] Test de renombrado fallido (no se escribió: el camino es el mismo que el del archivo roto, `update_in` devuelve `false` sin tocar nada).

## Aceptación

- Dos consultas en una carpeta temporal con `UNICORN_HOME` dejan `queries: 2` y tiempos sumados.
- `cargo test -p unicorn-core` en verde; los tests de salida existentes no cambian.

## Hecho

- `crates/unicorn-core/src/stats.rs`: `project_root`, `key`, `Project`/`Stats`/`Sample`, `measure` (anotaciones por hilo: `note_page` desde `run/page.rs`; caché con contadores atómicos de proceso y diferencia por consulta), `update_in` (temporal `stats.json.<pid>.tmp` + `rename`; si no se lee o no se renombra, no toca nada), `apply` (con `Project::close_search` y `min_set`: una sola regla para cerrar búsquedas y sumar proyectos, desde unicorn-stats-calidad), `record`, `record_index`, `reset`, `UNICORN_STATS=0`.
- `run::execute_in_measured` / `execute_measured`; `execute_in` sigue igual por fuera. CLI (`main.rs`): imprime, `flush` y después `stats::record`. MCP (`mcp.rs`): `std::thread::spawn` con el registro, la respuesta no lo espera.
- Tests: `stats::tests` (suma, intentos, consultas sin palabras, cierre de búsqueda, total con búsquedas en curso, p95, archivo roto no se pisa, el JSON no tiene texto), `run::tests_tools::measuring_counts_what_the_page_showed` y `tests/cli.rs::queries_are_counted_without_their_text_or_changing_the_output`.
