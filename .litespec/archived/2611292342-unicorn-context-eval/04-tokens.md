# 04 Tokens reales

**Resultado:** el número de tokens que muestra Unicorn se acerca al que mide el proveedor (±15 %) y por defecto se entrega lo mismo que hoy (opción b del usuario).

- Hoy: `estimate_tokens` = chars/4 (`crates/unicorn-core/src/tokens.rs`); presupuesto en caracteres = tokens·4 (`build_context`, `context.rs`); default `max_tokens: 1500` (`model.rs`); topes de ruta `SYMBOL_ROUTE_TOKENS` 300 y `MIXED_ROUTE_TOKENS` 400 (`retrieve.rs`). Medido: ~2.27 caracteres por token en código y en Markdown (Haiku).
- Decisión: una constante `CHARS_PER_TOKEN` (valor a fijar con la calibración, ~2.3) usada por `estimate_tokens` y por el presupuesto. Para entregar lo mismo: default 1500 → ~2600, topes 300/400 → ~520/~700 (mismos caracteres). Un solo factor: código y texto no difieren.
- Afecta también `read` y los tests que fijan presupuestos chicos.

## Tareas

- [x] Constante única y uso en estimación y presupuesto; defaults y topes reescalados a los mismos caracteres.
- [x] Calibración final: desvío recalculado con el estimador nuevo sobre las mediciones de Haiku ya hechas (sin relanzar agentes: el formato medido no cambió).
- [x] README EN/ES (tabla de defaults), skill ("≤1500 tokens"), descripción MCP de `max_tokens`; `cli.md` al cerrar.

## Aceptación

- `visible.py` con `--style all`: mismos caracteres por consulta que la base (±1 %) y mismas decisivas.
- Desvío estimación/proveedor ≤15 % en la calibración.
- fmt, clippy (también `--no-default-features`), `cargo test --workspace`.

## Evidencia (2026-11-29)

- `tokens.rs`: 2.4 caracteres por token como fracción 12/5; `estimate_tokens` = ceil(chars·5/12) y `chars_for` (presupuesto). `DEFAULT_MAX_TOKENS` 2500 (`model.rs`, también en clap de `search`/`read` y en la descripción MCP); `SYMBOL_ROUTE_TOKENS` 500 y `MIXED_ROUTE_TOKENS` 670 (`retrieve.rs`). Mismos caracteres que antes: 6000 / 1200 / 1608.
- Calibración: no se relanzaron agentes, porque el formato no cambió. Sobre lo ya medido (Δ 5339 tokens / 12098 caracteres en código; Δ 4464 / 10141 en texto), el estimador nuevo da 5041 y 4226: **−5.6 % y −5.3 %** de desvío (antes −43 %).
- A (`--style all`): caracteres iguales a la versión anterior (máx. 0.03 %), decisivas idénticas.
- Tests reescalados por 5/3 donde dependían de caracteres (90, 167, 83, 333, 500, 670, ~2500); `cargo test --workspace` en verde; fmt y clippy (también `--no-default-features`) limpios.
- Skill, README EN/ES y muestra (`TOKENS: ~147/500`) actualizados.

Docs: cli — tokens = caracteres/2.4 (calibrado con Haiku, desvío ~5 %); defaults 2500, ruta símbolo 500 y mixta 670 (los mismos caracteres que antes con /4).
