# 13 `--max-chars` como único límite

**Estado:** done (2026-11-30).

**Acuerdo (usuario, 2026-11-30):** "es más natural pensar en caracteres que en consumo de tokens". `--max-tokens` queda como alias oculto.

**Resultado:** `search` y `read` se limitan con `--max-chars`, y la cabecera muestra caracteres.

## Hallazgo

Hoy `search` tiene `--max-tokens` (default 2500, estimado `ceil(chars/2.4)`) y `--max-chars` opcional (se aplica el más restrictivo); `read` solo `--max-tokens` (`main.rs`). Hacen lo mismo con otra unidad.

## Contrato

- `--max-chars N` en `search` y `read`, default 6000 (= 2500 tokens × 2.4, mismo presupuesto que hoy).
- `--max-tokens N` sigue aceptado, oculto en `--help` y en la guía; se convierte a caracteres.
- Cabecera compact: `CHARS: ~x/6000` en lugar de `TOKENS: ~x/2500`. JSON: `chars` en lugar de `tokens` → `schema_version` 5 (junto con 11: `search` sin `names`).
- Bench privado: `visible.py`/`run_all.py` leen `chars` (o convierten), para comparar con las corridas anteriores.

## Tareas

- [x] Flags y conversión (`main.rs`, `tokens.rs` `chars_for`); MCP `max_chars` (y `max_tokens` aceptado sin documentar).
- [x] Render compact y JSON; `schema_version` 5.
- [x] Tests de cabecera y del alias.
- [x] Ajustar los scripts privados del bench.
- [x] `cli.md`, README EN/ES, skill (`LIMIT` → `--max-chars 15000`).

## Aceptación

- Sin flags, la salida tiene el mismo contenido que antes (solo cambia la cabecera).
- `--max-tokens 1000` y `--max-chars 2400` dan la misma salida.

## Implementado

- `DEFAULT_MAX_CHARS = 6000` (`model.rs`). `--max-chars` es el flag visible en `search`, `read` y `files`; `--max-tokens` sigue, oculto (`budget_chars`: con los dos gana el menor).
- `Response.tokens` → `chars: CharUsage {used, budget}`, ahora en caracteres exactos del render. `LimitKind::Tokens` se sacó: el corte se informa como `LIMIT: chars`. La cabecera pasa a `CHARS: usados/presupuesto`.
- Los topes internos de ruta siguen en tokens (`tokens_for` nuevo en `tokens.rs`). `eval` sigue informando tokens (`tokens_for(chars.used)`).
- `schema_version` 5. MCP: `max_chars` (y `max_tokens` aceptado sin documentar).
- Bench privado: no hizo falta tocarlo, porque `visible.py` mide el largo de la salida y no lee la cabecera.

## Verificación

- fmt, clippy (también `--no-default-features`), `cargo test --workspace` (todo en verde) y `go vet`/`go test` en `installer/`.
- A-base (39 filas) igual a `final`, salvo q08 natural (reservada): 20 → 21 líneas de contenido por el largo distinto de la cabecera. Las decisivas no cambian.

Docs: cli — presupuesto visible en caracteres (`CHARS:`, `--max-chars` 6000), `--max-tokens` oculto; topes internos en tokens.
