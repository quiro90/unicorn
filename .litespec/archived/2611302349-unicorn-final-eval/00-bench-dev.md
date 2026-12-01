# 00 Bench de desarrollo archivado

**Resultado:** `bench/` queda vacío para el kit nuevo. Lo de desarrollo sigue público, archivado en `.litespec/docs/bench-dev/`.

## Tareas

- [x] `git mv` de `bench/BENCHMARKS.md`, `prompt-agente.md`, `prompt-contexto.md`, `visible.py` y `results/` a `.litespec/docs/bench-dev/`. El contenido no cambia; ya tiene la nota "pruebas de desarrollo, no resultados definitivos".
- [x] `bench/fixtures-basic.json` pasa a `tests/fixtures/basic-queries.json`. Ajustar:
  - la ruta en `crates/unicorn-cli/tests/search.rs`;
  - la ayuda de `EvalArgs` (`main.rs`, "ver `bench/`" → `tests/fixtures/basic-queries.json`);
  - el `root` relativo dentro del JSON, si cambia.
- [x] Reparar enlaces: `.litespec/docs/benchmarks.md` (apunta a `bench-dev/` y anuncia el kit nuevo en `bench/`), `README.md` y `README.ES.md`, `.litespec/docs/index.md`.
- [x] `.gitignore`: conservar `bench/*.local.*` y sumar `bench/llama.cpp/` y `bench/work/`, donde van los temporales del runner.

## Aceptación

- `cargo test --workspace` en verde, incluido el test que usa las consultas del fixture.
- `unicorn eval tests/fixtures/basic-queries.json` da las mismas métricas que antes.
- No queda ningún enlace roto en `.litespec/` ni en los README (el chequeo de enlaces relativos que se usó al archivar `unicorn-agent-controls`).

## Hecho (2026-11-30)

- `git mv` de `BENCHMARKS.md`, `prompt-agente.md`, `prompt-contexto.md`, `visible.py` y `results/` a `.litespec/docs/bench-dev/`. El contenido no cambió, salvo dos enlaces relativos que la mudanza rompía: el del fixture en `BENCHMARKS.md` y el de `SKILL.md` en `prompt-agente.md`.
- `tests/fixtures/basic-queries.json` con `root: "basic"`; `search.rs` (`eval_fixtures_basic_has_full_recall`) y la ayuda de `EvalArgs` apuntan ahí.
- Enlaces: `benchmarks.md`, `index.md`, `README.md` y `README.ES.md` apuntan a `bench-dev/` y al kit nuevo (`bench/README.md`).
- `.gitignore`: `bench/llama.cpp/` y `bench/work/`.
- Los `bench/*.local.*` (privados, ignorados) siguen en `bench/` sin tocar.

**Checks:**
- `unicorn eval` (JSON) da el mismo resumen antes y después: recall 1.0, MRR 1.0, nDCG 1.0, precisión 0.364, tokens 190.4. Solo cambia la latencia.
- `cargo test --workspace` en verde.
- Chequeo de enlaces relativos en `.litespec/**`, los README y `bench/*.md`: 0 rotos.

Docs: benchmarks.md — el bench de desarrollo está en `.litespec/docs/bench-dev/`; las consultas públicas de `eval` están en `tests/fixtures/basic-queries.json` (`root` relativo al JSON).
