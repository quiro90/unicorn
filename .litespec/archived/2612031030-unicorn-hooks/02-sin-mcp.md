# 02 Quitar el MCP (Rust)

**Estado:** done (2026-12-03).

**Resultado:** el binario no tiene servidor MCP ni sus dependencias.

## Contrato

- Se borran `crates/unicorn-cli/src/mcp.rs`, `Command::Mcp` y `"mcp"` en `is_own`.
- Se quitan `rmcp` y `tokio` de `crates/unicorn-cli/Cargo.toml` si nada más los usa.
- `run::guide()` se queda: es la fuente del texto para el hook de inicio de sesión (paso 04). Se ajusta su comentario.
- `unicorn mcp` pasa a ser un comando desconocido, con el mismo error que cualquier otro.
- Se quitan los tests del MCP en `tests/cli.rs`. El test `every_command_in_the_skill_is_whitelisted` se queda.

## Tareas

- [x] Borrar el módulo, el subcomando y las dependencias.
- [x] Ajustar tests y el comentario de `run::guide()`.

## Aceptación

- `cargo build` y `cargo test --workspace`, con y sin `--no-default-features`, en verde.
- `cargo tree -p unicorn-cli` no muestra `rmcp`.

## Hecho

- Borrados `mcp.rs`, `Command::Mcp`, `"mcp"` en `is_own`, `rmcp` y `tokio`; `cargo tree -p unicorn-cli` ya no los muestra.
- Quitados el test del MCP de `tests/cli.rs` y sus ayudas JSON-RPC. `run::guide()` queda como guía del hook de inicio de sesión.
