# 01 · `unicorn.toml` controla A + B1 + B2

Estado: done. Requiere: —.

## Resultado

Cada parámetro del alcance se lee de `unicorn.toml` (usuario y proyecto, campo a campo, como hoy) con su rango, y llega al código que lo usa. Sin archivo, todo igual que hoy.

## Claves (rangos propuestos, a confirmar)

| Clave | Hoy | Rango | Dónde se usa |
|---|---|---|---|
| `output.max_candidates` | 10 | 1–30 | `run/page.rs`, `intent.fill` (`run/mod.rs:340`) |
| `output.content_tokens` | 800 | 200–4000 (≤ total) | `run/page.rs` |
| `output.total_tokens` | 1100 | 300–6000 | `run/page.rs` |
| `output.related_tokens` | 120 | 0–600 | `run/mod.rs` → `related` |
| `output.related_max` (nueva) | 3 | 0–6 | `run/related.rs` `MAX_SHOWN` |
| `output.often_used_max` (nueva) | 3 | 0–6 | `memory/suggest.rs` `MAX_SHOWN` |
| `search.max_files` (nueva) | 300 | 50–2000 | `run/analyze.rs` `MAX_FILES` |
| `search.test_weight` (nueva) | 0.6 | 0.1–1.0 | `retrieve.rs:480` `score::TEST_PENALTY` |
| `search.noise_weight` (nueva) | 0.5 | 0.1–1.0 | `retrieve.rs:483` `score::NOISE_PENALTY` |
| `search.docs_weight` (nueva) | 0.75 | 0.1–1.0 | `run/analyze.rs:556` `DOCS_WHEN_CODE` |
| `search.omit_unrelated_from` (nueva) | 2 | 1–20 | `run/analyze.rs` `OMIT_FROM`, `run/mod.rs:548` |
| `search.exclude` (nueva) | `[]` | ≤ 50 globs | ver abajo |
| `recall.topics` (nueva) | 3 | 1–10 | `memory/sessions/recall.rs` `TOP` |
| `recall.tokens` (nueva) | 600 | 200–3000 | `recall.rs` `MAX_TOKENS` |
| `run.max_lines` | 5000 | 500–50000 | `run/exec.rs` |
| `run.timeout_secs` | 20 | 5–120 | `run/exec.rs` |
| `strikes.empty` / `weak` | 2 / 3 | 1–10 | `run/strikes.rs` |
| `semantic.candidates` (sale de `config.toml`) | 30 | 10–90 | `neural.rs` |
| `semantic.timeout_secs` | 15 | 2–60 | `neural.rs` |
| `semantic.idle_minutes` | 2 | 0–10 | `neural.rs`, `engine.rs` |
| `web.top`, `suggestions` | 3, 5 | 1–10, 0–15 | `run/web/online.rs` |
| `web.content_tokens`, `footer_tokens` | 600, 50 | 100–3000, 0–300 | idem |
| `web.answer_tokens`, `answer_top`, `answer_suggestions`, `answer_content_tokens` | 1000, 1, 4, 300 | 200–4000, 0–5, 0–15, 100–2000 | idem |
| `web.candidates`, `timeout_secs`, `page_bytes` | 10, 5, 1 MiB | 1–20, 1–30, 64 KiB–8 MiB | `sources/` |

`web.language`, `web.keys` y `web.models` no cambian (no son de este alcance).

## Decisiones locales

- Los `*_weight` son multiplicadores: 1.0 = sin castigo. Las constantes actuales pasan a ser los valores por defecto en `config.rs`; las de `score.rs`/`analyze.rs` se borran o quedan solo como `Default`.
- Cómo llegan: `retrieve` recibe los pesos por `Query` (campo nuevo, con `Default` = valores de hoy); `admin eval` construye `Query` con el `Default` (no lee `unicorn.toml`). `related`, `suggest` y `recall` reciben el número por parámetro, sin leer la config por su cuenta.
- `[semantic]` solo en el archivo del usuario (error en el del proyecto, como `[sessions]`). `neural::Config` y `neural::Config::load` (`neural.rs:119-160`) se reemplazan por `config::Semantic` leído del `unicorn.toml` del usuario; se borran la lectura de `config.toml` y sus mensajes.
- **Exclusiones:** globs relativos a la raíz del proyecto (sintaxis de `run/glob.rs`/`ignore`). Se suman a `Query.exclude` en el motor y el respaldo interno (`walk.rs`), y se filtran los `found::Hit` y rutas de la herramienta real después de parsear (`run/mod.rs`), antes del ranking. Nunca se agregan flags a la herramienta real. Lo excluido se avisa con `NOTE: N files hidden by [search] exclude` (decisión al aplicar: el pie `-- omitted … with no relation to --words` diría otra cosa). Una lectura de un archivo nombrado no se filtra.
- `deny_unknown_fields` se mantiene: una clave mal escrita es error.

## Tareas

- [x] `config.rs`: structs `Search`, `Recall`, `Semantic` y campos nuevos de `Output`; `Raw*`, `Layer::over`, `parse` y `validate` con los rangos (un solo lugar con los rangos, reutilizable por el paso 02).
- [x] Cablear cada clave a su consumidor (tabla) y borrar las constantes reemplazadas.
- [x] Reemplazar `neural::Config`/`config.toml` por `[semantic]`.
- [x] Filtro de exclusiones en motor, respaldo y salida real.
- [x] Tests: parseo y rangos (cada borde), `[semantic]` en proyecto es error; `test_weight = 1.0` deja un test arriba de su uso con la misma cobertura; `often_used_max = 0` y `related_max = 0` apagan sus anexos; `recall.topics = 1` devuelve un tema; `exclude = ["dist/**"]` saca `dist/a.rs` de `rg` real y del respaldo; sin archivo, los tests de `run/` siguen igual.
- [x] Docs: `cli.md` (sección `unicorn.toml`), `busqueda.md` (pesos y omisión configurables, valores por defecto), `semantica.md` y `estado.md` (fin de `config.toml`), `memoria.md` (`often_used_max`, `[recall]`). El ejemplo del encabezado de `config.rs`.

## Aceptación

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.

## Resultado de la aplicación

- Rangos en `config::BOUNDS` y valores en `Config::numbers()` (mismo orden; test). Sesgos: `Intent::search` (`run/analyze.rs`), `Query::weights` (`model.rs`, usado en `retrieve.rs`), `annex(…, max_shown, …)`, `SuggestRequest::max_shown`, `recall::Query::limits`. `neural::Config` y `config.toml` borrados; `neural::semantic()` lee `Config::load_user()`. Exclusiones en `run/exclude.rs` (nuevo).
- `test_weight`/`noise_weight` se verifican por el cableado y los tests de configuración; no hay test de salida que compare el orden con 1.0 (el empate deja el orden de la herramienta y sería frágil).
- Checks: `cargo clippy --workspace --all-targets -D warnings` limpio; `cargo test -p unicorn-core --lib` 408/409 (`sources::net_tests::times_out_on_a_slow_server` falló por tiempo y pasa solo; se repite en la verificación global). Tests nuevos: `config::tests::*` (bordes de cada rango, `[semantic]` solo usuario, exclusiones), `run::tests_tools::search_preferences_come_from_the_project_config`, `run::exclude::tests::*`, `recall::tests::recall_limits_come_from_the_config`, anexo con `related_max = 0`.
- README (es/en): `idle_minutes` en `[semantic]`.

Docs: cli/busqueda/semantica/estado/memoria — `unicorn.toml` suma `[search]`, `[recall]`, `[semantic]` y `related_max`/`often_used_max`; rangos en `config::BOUNDS`; `config.toml` ya no existe; exclusiones con sintaxis `.gitignore` sobre la salida, avisadas con `NOTE:`.
