# 01 · Modelo de origen y fusión entre fuentes

Execution: medium

**Resultado:** cualquier resultado (local, web o MCP) tiene un origen y una ref canónica. `search` puede fusionar varias fuentes en un solo ranking, con una línea `SOURCES`. Sin fuentes externas, la salida es la misma que hoy.

## Decisiones
- `Origin` es nuevo en `model.rs`: `Local { path, lines }` | `Web { source, url }` | `Mcp { server, id, url: Option }`. Lo llevan `Candidate` y `Fragment` en lugar de `path`/`start_line`/`end_line`. El JSON sube de `schema_version` y no conserva el formato anterior.
- Ref canónica: `path:a-b` | `web:<url normalizada>` | `mcp:<server>:<id>`. La usan la dedup, `memory::list_hash` y `read` (paso 05).
- Trait nuevo `Source` (`crates/unicorn-core/src/sources/mod.rs`): `name()`, `search(&SourceQuery) -> Result<Vec<Candidate>>` y `read(&Ref) -> Result<Document>` (este último se implementa en 05). `LocalSource` envuelve `retrieve::retrieve` sin cambiarlo.
- Scoring externo: BM25F sobre título (peso 2) y descripción (peso 1), con IDF tomado del lote de cada fuente y normalizado de 0 a 1 contra el mejor candidato. Sirve para `high`/`medium`, `COVERAGE` y `LOW`/`CUT`.
- Orden final: con una fuente, el de esa fuente; con varias, `fuse::rrf` (K 60) entre las listas de cada fuente, más la dedup por ref. El orden propio del servidor MCP también entra como señal RRF.
- Las fuentes corren en paralelo, cada una con su timeout (5 s por defecto). Un error de fuente no rompe la búsqueda: sale `✗ <motivo>` en `SOURCES: local ✓2 · wikipedia ✓3 · jira ✗ timeout`.
- `Query` suma `web: Vec<String>` y `mcp: Vec<String>`. Si alguno no está vacío, solo se busca en lo nombrado: `paths` deja de valer `["."]` por defecto y local solo se usa si se pasa `--path` de forma explícita.

## Tareas
- [ ] `Origin`, la ref canónica y la migración de `Candidate`/`Fragment`/`render_*`/`memory` (sin cambiar la salida local en compact).
- [ ] El trait `Source`, `LocalSource`, el scorer de título y descripción, y el orquestador paralelo con timeout y `SOURCES`.
- [ ] `--web`/`--mcp` en clap (listas separadas por comas) y la regla "lo nombrado es lo que se busca". Un nombre desconocido da un error que lista los disponibles; el registro de fuentes queda inyectable para los tests.
- [ ] Tests con fuentes falsas en memoria: fusión, dedup, una fuente con timeout, `--offset` y memoria con resultados externos.

**Hecho (2026-11-29).** Executed: executor; corrections: 0.
- Evidencia: `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace` en verde (core 158, CLI search 47, mcp 3). Tests en `sources/tests.rs` (timeout `✗`, fuente desconocida, fusión y dedup, offset, memoria, scoring) y en `tests/search.rs` (origin local, `--web nope`).
- Ajustes del contrato:
  - `Source::search` recibe `&Query`, no un `SourceQuery`;
  - `Origin` está aplanado en el JSON con `"origin":"local|web|mcp"`, y lo local conserva `path`/`lines`;
  - `schema_version` 2;
  - los externos llevan el título en `symbol` y la descripción en `content`.
- Interfaz para los pasos siguientes: `sources::{Source, SourceKind, Document, Registry, LocalSource, DEFAULT_TIMEOUT}`, `Registry::register(impl Source)` y `Registry::retrieve(&Query, Arc<dyn Source>)`. La CLI tiene `fn registry()` vacío en `main.rs`.

Docs: busqueda.md — `Origin` + ref canónica (`path:a-b`, `web:<url>`, `mcp:<server>:<id>`); las fuentes externas se puntúan con BM25F sobre título (2) y descripción (1) y se fusionan por RRF con dedup por ref; un fallo de fuente sale `✗` en `SOURCES` sin romper la búsqueda.

## Aceptación
- `cargo test --workspace` pasa, y los tests de salida local existentes no cambian (salvo `schema_version` en el JSON).
- Con una fuente falsa `fake` que tarda más que el timeout y otra que devuelve 2: aparece `SOURCES: ok ✓2 · fake ✗ timeout` y el estado no es `empty`.
- `--web nope` da error y lista las fuentes registradas.
