# 10 `--regex` como flag propio

**Estado:** done (2026-11-30).

**Acuerdo (usuario, 2026-11-30):** "si `--mode` solo tiene regex, ¿para qué complicarlo?". Se usa `--regex` porque es el modo que más se usa (8 veces en B; los semánticos, ninguna) y la IA lo conoce de `rg -e` / `grep -E`. `--mode` se queda para `semantic`/`hybrid` (dependen del motor local). Misma sintaxis en `search` y `read` (paso 12).

**Resultado:** `search --regex "PATRÓN"` busca un patrón sin escribir `--mode regex`.

## Contrato

| | Palabras | Patrón | Por significado |
|---|---|---|---|
| `search` | `search "build cache"` (o `--query "…"`) | `--regex "MAX_\w+"` | `--mode semantic` / `hybrid` |

- Palabras y `--regex` a la vez → error claro ("usá palabras o --regex, no los dos").
- `search --query "…"` se acepta como alternativa al argumento posicional (igual que en `read`).
- `--mode regex` sigue funcionando como alias oculto (no se documenta). `--mode text|symbol` siguen como hoy (`ModeArg`, `main.rs`), sin nombrarse en la guía.
- MCP: parámetro `regex` (string) en `search`; `query` y `regex` son excluyentes.

## Tareas

- [x] `--regex` y `--query` en `SearchArgs` (`main.rs`); validación; mapeo a `ModeArg::Regex`.
- [x] MCP: parámetro `regex`.
- [x] Tests: `--regex` da lo mismo que `--mode regex`; ambos a la vez da error; `--query` da lo mismo que el posicional.
- [x] `cli.md`, README EN/ES.

## Aceptación

- `search --regex "MAX_\w+ ="` y `search "MAX_\w+ =" --mode regex` dan la misma salida.
- `search "x" --regex "y"` → error claro.

## Implementado

- `SearchArgs`: `--query` (`id = query_flag`, excluye al posicional) y `--regex` (excluye a los dos). `SearchArgs::resolve_query` los pasa a la consulta; `--regex` con un `--mode` que no sea regex da error. `ModeArg::Regex` queda oculto en `--help` (`#[value(hide = true)]`), pero sigue andando.
- MCP: parámetro `regex`.
- Tests `regex_flag_equals_mode_regex_and_query_flag_equals_positional` (CLI) y `files_and_regex_match_the_cli` (MCP).

## Verificación

- fmt, clippy (también `--no-default-features`), `cargo test --workspace` (todo en verde) y `go vet`/`go test` en `installer/`.

Docs: cli — `--regex` = `--mode regex` (alias oculto); `--query` = posicional; `--mode` documentado solo para semantic/hybrid.
