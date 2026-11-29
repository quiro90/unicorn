# 03 — `unicorn map`, README y cierre de la fase 1

Estado: done · Prerrequisitos: 01, 02
Execution: medium

## Resultado

El agente puede orientarse en un proyecto desconocido con `unicorn map` y la CLI de la fase 1 queda documentada y verificada de punta a punta (base para la Skill de la fase 2).

## `map` (nuevo `crates/unicorn-core/src/map.rs`)

`unicorn map [--path P] [--depth 2] [--include G] [--exclude G] [--format compact|json]`. Reutiliza `walk.rs` (mismas exclusiones e ignores).

```
ROOT: .  FILES: 124  LANGS: rust 80, md 20, toml 4
crates/ 96
  unicorn-cli/ 6 rust
  unicorn-core/ 90 rust
docs/ 20 md
Cargo.toml
```
- Directorios ordenados por nombre con conteo recursivo de archivos y extensión dominante; archivos sueltos de la raíz listados hasta 20 (`+n more`).
- Profundidad por `--depth`; directorios más allá se resumen en su padre.
- Lenguaje = extensión (tabla pequeña: rs→rust, md→md, ts/tsx→ts, js→js, py→python, dart→dart, go→go, toml, json, yaml; otras → extensión).

## Tareas

- [x] `map.rs` + subcomando en `main.rs`, compact y json.
- [x] Test de integración de `map` sobre `tests/fixtures/basic` (no lista `.env` ni ignorados).
- [x] `README.md` (nuevo) en la raíz: propósito en 3 líneas, instalación (`cargo install --path crates/unicorn-cli`), `search` y `map` con ejemplos y salida de muestra, tabla de flags y valores por defecto, reglas de límites, exclusiones de seguridad.
- [x] Ejecución de verificación de la fase 1 (abajo) y registro de resultados en este paso.

## Aceptación

- `unicorn map --path tests/fixtures/basic` muestra conteos correctos y no incluye archivos sensibles ni ignorados.
- Verificación de fase (requerida, registrar resultados aquí):
  - `cargo test --workspace` y `cargo clippy --workspace -- -D warnings` sin errores en Windows.
  - `cargo install --path crates/unicorn-cli` y `unicorn search "build_context budget" --path .` sobre el propio repo → top-5 contiene `crates/unicorn-core/src/context.rs`; tiempo < 1 s (repo pequeño).
  - Salida con `--max-tokens 500` ≤ 500 tokens estimados.
- Usuario (opcional): `cargo test --workspace` en Linux/macOS o WSL.

## Resultados de ejecucion (litespec-medium, intento 1)

- `map.rs` + subcomando `map` (compact/json; `--path`, `--depth` 2, `--include`, `--exclude`); reutiliza `walk.rs` (mismas exclusiones; no filtra binarios/grandes, a diferencia de `search`, porque cuentan como archivos del proyecto).
- `unicorn map --path tests/fixtures/basic`: `FILES: 8`, `src/ 3 rust`, `web/ 1 ts`, `docs/ 1 txt`, `generated/ 1 rust`, raiz `README.md`, `blob.bin`; sin `.env`, `secret.pem` ni `ignored.txt`.
- Tests nuevos en `crates/unicorn-cli/tests/search.rs`: `map_counts_and_excludes_sensitive_and_ignored`, `map_json_and_depth`.
- `cargo test --workspace`: OK (17 unit core + 29 integracion cli, 0 fallos) en Windows.
- `cargo clippy --workspace -- -D warnings`: sin avisos.
- `cargo install --path crates/unicorn-cli`: OK (`unicorn.exe` en `~/.cargo/bin`).
- `unicorn search "build_context budget" --path .`: top-5 = context.rs (x3), main.rs, lib.rs; top-1 `crates/unicorn-core/src/context.rs:12-39 build_context`; tiempo 0.05 s (release).
- `unicorn search "render" --path . --max-tokens 500`: 1977 chars = 495 tokens estimados <= 500 (`TOKENS: ~495/500`, `LIMIT: tokens`).
- README.md creado en la raiz (espanol).
- Pendiente opcional del usuario: `cargo test --workspace` en Linux/macOS/WSL.

Executed: executor; corrections: 0
Verificación (principal, 2026-11-28): `cargo test --workspace` → 17 + 29 passed; clippy `-D warnings` limpio; `unicorn` instalado: `map --path .` correcto; `search "sensitive exclusions" --path crates --max-tokens 300` → ~295/300, `LIMIT: tokens`.
Docs: cli-usage — README.md en la raíz documenta search/map, límites y exclusiones; `map` cuenta binarios y grandes (search los omite).
