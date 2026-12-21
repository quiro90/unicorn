# 03 · Fuentes web preseteadas

Execution: medium

**Prerrequisitos:** 01 (`Source`, `Candidate` con `Origin::Web`) y 02 (cliente HTTP, caché y config).

**Resultado:** `unicorn search "x" --web wikipedia,stackoverflow,…` devuelve candidatos con título, descripción y URL de cada fuente, rankeados con el modelo común.

## Fuentes (las comprobaciones están en spec.md)
| Nombre | Endpoint | Nota |
|---|---|---|
| `wikipedia` | Action API `list=search` en `<lang>.wikipedia.org` | el idioma sale de la config/SO |
| `stackoverflow` | `api.stackexchange.com/2.3/search/advanced` | 300/día; `backoff`; respuesta gzip |
| `github` | `api.github.com/search/{repositories,issues}` | 10/min; sin código |
| `hackernews` | `hn.algolia.com/api/v1/search` | |
| `arxiv` | `export.arxiv.org/api/query` (Atom) | 1 cada 3 s |
| `crates` | `crates.io/api/v1/crates?q=` | 1/s (asumido: verificar el límite al implementar) |
| `npm` | `registry.npmjs.org/-/v1/search` | |
| `pypi` | `pypi.org/pypi/<nombre>/json` | solo nombre exacto (no hay API de búsqueda) |
| `ddg` | `html.duckduckgo.com/html/` | best effort; tolera cambios de HTML y bloqueo |

## Tareas
- [ ] Un adaptador por fuente (`sources/web/<nombre>.rs`): petición → `Candidate { origin: Web, título, descripción }`, hasta el límite de candidatos.
- [ ] Un registro de fuentes web con la línea de "para qué sirve" de cada una (la usa el paso 07).
- [ ] Fixtures JSON/Atom/HTML reales recortados en `crates/unicorn-core/tests/fixtures/web/` y servidor local; la URL base de cada adaptador es inyectable.

**Hecho (2026-11-29).** Executed: executor; corrections: 1 (aislar el estado de los tests con `UNICORN_HOME` y el error "desactivada").
- Evidencia: fmt, clippy (con y sin `--no-default-features`) y `cargo test --workspace` en verde (core 178 + 10 de integración en `tests/web_sources.rs`, CLI 47, mcp 3). Fixtures escritos a mano en `tests/fixtures/web/`. Ningún test escribe en `~/.unicorn`.
- Estructura:
  - `sources/web/mod.rs`: `Spec` estático por fuente (`requests: fn(&Ctx) -> Vec<Request>`), `Hit`/`Reply` y un único `WebSource` con la salud central (timeout o conexión → `record_timeout`).
  - `util.rs` reúne los helpers JSON/HTML.
  - Un archivo por fuente.
- Dependencias: `quick-xml` 0.42 y `scraper` 0.29, detrás de `web`.
- CLI: `registry(&Query)` solo abre config y store si hay `--web`. `Source::purpose()` y `Registry::purposes()` dan el "para qué sirve" en inglés. Una fuente desactivada pedida da `fuente \`x\` desactivada: <motivo> (unicorn sources --refresh)`.
- `UNICORN_HOME` (oculta) redirige `~/.unicorn` (tmp y `sources.toml`); la definen `index::{HOME_ENV, user_dir}`.
- Supuestos: crates.io a 1/s sin verificar; GitHub con intervalo de 1 s, más caché de 1 h, por el timeout de 5 s; el gzip de Stack Exchange no se probó contra el servicio real.

Docs: fuentes.md — las 9 fuentes y su "para qué sirve"; un `Spec` declarativo por fuente con un único `WebSource`; la salud se actualiza solo con timeouts o fallas de conexión; `UNICORN_HOME` aísla el estado en los tests.

## Aceptación
- Por fuente: el fixture da los candidatos esperados (título, URL y descripción sin HTML).
- `ddg` con HTML irreconocible devuelve `✗ formato desconocido`, no un panic.
- Ninguna llamada real en `cargo test`.
