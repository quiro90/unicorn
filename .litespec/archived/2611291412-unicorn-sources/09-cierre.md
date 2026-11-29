# 09 · Documentación, tamaño y verificación global

Execution: easy

**Prerrequisitos:** 01–08 y 10–12.

**Revisión cerrada (2026-11-29).**
- README (EN/ES): Brave con key, MCP opcional de solo lectura, keys en el almacén seguro, la sección de seguridad y el ejemplo de `sources.toml` con `[keys]`, `[mcp]` y `[mcp.x.env] key:`.
- `fuentes.md` suma las secciones "Keys y Brave" y "Seguridad"; `instalador.md` describe las dos preguntas.
- Tamaño release (Windows, sin embeddings):
  - **con `web`: 25 340 416 B (+35 % sobre la base)**;
  - sin `web`: 22 154 752 B (+18 %);
  - `keyring` suma ~150 KB.
- Verificación global repetida:
  - fmt ok;
  - clippy `-D warnings` ok, con y sin `--no-default-features`;
  - `cargo test --workspace` ok (core 238, `mcp_source` 21, `web_sources` 14, CLI search 47, read 10, mcp 6), y sin features (core 206);
  - `go vet`/`go test` ok.

## Tareas
- [ ] `README.md` y `README.ES.md`: secciones cortas sobre fuentes, `read`, privacidad y `sources.toml`.
- [ ] `.litespec/docs`: actualizar `cli.md` y `busqueda.md`, y crear `fuentes.md` (enlazado desde `index.md`).
- [ ] Medir el binario release con y sin `--no-default-features` y registrar el delta en `fuentes.md`.
- [ ] La verificación global de spec.md, incluida `--features embeddings`.

**Base medida (antes del cambio):** `cargo build --release -p unicorn-cli` (default features, sin embeddings) → `unicorn.exe` 18 761 728 bytes (Windows, 2026-11-29).

**Estado:** las tareas están hechas y falta un check (lo corre el usuario). Executed: principal; corrections: 0.
- [x] `README.md` y `README.ES.md`: sección "External sources / Fuentes externas" y flag `--web/--mcp`.
- [x] `.litespec/docs`: `fuentes.md` (nuevo, enlazado en `index.md`), `cli.md`, `busqueda.md` e `instalador.md`.
- [x] Tamaño release (Windows, sin embeddings):
  - base: 18 761 728 B;
  - **con `web` (default): 25 186 304 B (+34 %)**;
  - con `--no-default-features`: 22 001 152 B (+17 %; el cliente MCP, tokio process y el store están siempre).
  - El build release solo muestra el mensaje informativo del linker MSVC (`linker_messages`), no un aviso de código.
- [x] Verificación global (2026-11-29):
  - `cargo fmt --all --check` ok;
  - clippy `-D warnings` ok, con y sin `--no-default-features`;
  - `cargo test --workspace` ok (core 213, CLI search 47, mcp_source 14, web_sources 10, read 9…), también con `--no-default-features` (core 192);
  - en `installer/`, `go vet ./...` y `go test ./...` ok.
- [x] `cargo clippy --workspace --all-targets --locked --features unicorn-cli/embeddings --target-dir target/emb -- -D warnings`: ok, sin avisos (2026-11-29, 5 min 44 s), con `LIBCLANG_PATH=<repo>\target\native-tools\clang\native` y el CMake de VS 18 en el PATH.

**Hecho (2026-11-29).** Executed: principal; corrections: 0.

Docs: semantica.md — para compilar con embeddings en esta máquina, `LIBCLANG_PATH=<repo>\target\native-tools\clang\native` y el CMake de Visual Studio en el PATH.

## Aceptación
- Todos los comandos de la verificación global pasan.
- El delta de tamaño queda documentado.
