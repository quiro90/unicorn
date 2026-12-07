# 02 · Valores por defecto más cortos

## Resultado

Sin `unicorn.toml`, o después de «Restablecer», Unicorn usa estos valores:

| Clave | Antes | Ahora |
|---|---|---|
| `output.content_tokens` («Espacio para los mejores») | 800 | 700 |
| `output.total_tokens` («Tope de la respuesta») | 1100 | 1000 |
| `web.answer_tokens` («Respuesta de una API») | 1000 | 800 |

La pantalla Avanzado los muestra sin cambios en el frontend, porque los toma de `unicorn settings` (`config::catalog`).

## Contexto

- `crates/unicorn-core/src/config.rs`: el comentario de módulo (líneas ~9-10 y ~62), `Default` de `Output` (`content_tokens: 800`, `total_tokens: 1100`) y de `Web` (`answer_tokens: 1000`), y el test `assert_eq!(cfg.output.total_tokens, 1100)` (~1149).
- `crates/unicorn-core/src/run/tests_tools.rs:137-139`: «tope total de 1100 tokens» → `<= 1100 + 60`.
- Rangos del catálogo: hay que revisar que los nuevos valores sigan dentro (`total_tokens >= content_tokens`; `answer_content_tokens = 300 <= answer_tokens`, si existe esa regla).
- Docs: `.litespec/docs/cli.md`, `fuentes.md` e `instalador.md` (si nombran los números), y `README.md` y `README.ES.md`.

## Decisiones

- Sin migración: un `unicorn.toml` con 800, 1100 o 1000 escritos se respeta tal cual.
- `admin eval` mide con los valores por defecto, así que sus números pueden moverse. No se corre el benchmark, salvo que el usuario lo pida.

## Tareas

- [x] `config.rs`: los tres valores por defecto y el comentario de módulo; actualizar los tests que los fijan.
- [x] `tests_tools.rs`: tope de 1000 (comentario y aserción).
- [x] `grep` en `crates/` de otros tests que dependan de 800, 1100 o 1000 como valor por defecto (salida por etapas, web) y ajustarlos.
- [x] Docs y README es/en.

## Aceptación

- Requerido: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace`.
- Ejemplo: `unicorn settings` muestra `default` 700, 1000 y 800 en esas claves.
- Usuario: en Avanzado, «Restablecer todo» muestra 700, 1000 y 800.

## Estado: done (2026-12-07)

- Checks: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace` ok (25 + 9 + 458 + 1 + 20). Solo `config.rs` (defaults, comentario y test) y `tests_tools.rs` fijaban los números.
- Docs: `cli.md`, `fuentes.md`, `README.md` y `README.ES.md`.

Docs: cli.md y fuentes.md. Defaults `[output] content_tokens` 700, `total_tokens` 1000; `[web] answer_tokens` 800.
