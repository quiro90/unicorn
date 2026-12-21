# 01 — Servidor MCP `unicorn mcp`

Estado: done · Prerrequisitos: ninguno
Execution: medium | review: la salida por MCP es igual a la de la CLI; las descripciones dependen del motor instalado

## Resultado

`unicorn mcp` arranca un servidor MCP por stdio con 4 herramientas: `search`, `map`, `status` e `index`. Un cliente (Claude Code, Codex o Copilot) lo registra con `claude mcp add unicorn -- unicorn mcp` y recibe el mismo texto que da la CLI.

## Diseño

**Paridad con la CLI.** El MCP no arma `Query` por su cuenta.
- Cada herramienta convierte sus parámetros JSON en un argv de la CLI y lo parsea con clap, como ya hace `eval` con `SearchOnly` en `crates/unicorn-cli/src/main.rs`.
- Así los defaults son los mismos: sinónimos activos, `min_score`, límites y `detail`.

**Refactor en `main.rs`.** `search`, `map`, `status_cmd` e `index_cmd` pasan a devolver `Result<String>` en lugar de imprimir.
- `main` imprime ese resultado.
- El MCP llama a las mismas funciones.
- La salida de la CLI no cambia: los tests existentes deben pasar sin tocarlos.

**Módulo nuevo `crates/unicorn-cli/src/mcp.rs`.**
- Subcomando `Mcp` en `Command`.
- Dependencias nuevas, solo en `unicorn-cli`:
  - `rmcp` (3.x, versión actual en crates.io): features de servidor, transporte stdio y macros, si convienen;
  - `tokio`, con las features mínimas;
  - `schemars`, si `rmcp` lo pide.
- Las búsquedas son síncronas y pueden cargar modelos, así que van en `tokio::task::spawn_blocking`.
- Nada en stdout aparte del protocolo: los avisos van a stderr.

**Herramientas y parámetros.** Son los mismos de la CLI, con nombres en snake_case.

| Herramienta | Parámetros | Notas |
|---|---|---|
| `search` | `query` (obligatorio), `path`, `include[]`, `exclude[]`, `mode`, `detail`, `max_tokens`, `offset`, `fresh`, `format` (`compact` por defecto o `json`), `no_synonyms`, `stem`, `prf` | Repetir la misma llamada entrega la página siguiente (memoria). |
| `map` | `path`, `depth`, `include[]`, `exclude[]` | — |
| `status` | `path` | — |
| `index` | `path` | Puede tardar; la descripción lo dice. |

- `path` por defecto es el directorio de trabajo del proceso.
- Los errores se devuelven como resultado de herramienta con `isError`, no como error JSON-RPC, para que la IA lea el mensaje.

**Descripciones según el motor.** Se calculan al arrancar con `neural::semantic_status()` o con la config que lee `neural.rs`.

- **Motor `none`, o sin config:**
  - el enum de `mode` es `auto | symbol | regex` (los modos léxicos que acepta `ModeArg`);
  - ninguna descripción menciona `semantic`, `hybrid`, potion ni Qwen.
- **Motor `potion` o `qwen`:**
  - se agregan `semantic` y `hybrid`;
  - la descripción nombra solo el motor activo;
  - si el motor es potion, no se menciona el reranker.

**Guía para la IA.** La descripción de `search` lleva la guía esencial de `skills/unicorn/SKILL.md`, resumida:
- cómo formular la consulta;
- `ROUTE` y `COVERAGE ✗`;
- `FAMILY`;
- `LOW`/`CUT`;
- `low_confidence` y `empty`;
- repetir la llamada para ver más.

Las instrucciones del servidor (`instructions` en `initialize`) dicen en 1–2 líneas cuándo usar Unicorn.

**Sesión.** Si no está definido `UNICORN_SESSION`, el proceso fija un id propio al arrancar (por ejemplo `mcp-<pid>-<timestamp>`), para que la memoria de búsqueda no se mezcle con otras sesiones.

## Tareas

- [x] Refactor: las funciones de los comandos devuelven `String`; `main` imprime.
- [x] `mcp.rs` con las 4 herramientas, parámetros, conversión a argv, `spawn_blocking` e `instructions`.
- [x] Descripciones y enum de `mode` según el motor.
- [x] Test de integración nuevo (`crates/unicorn-cli/tests/mcp.rs`):
  - lanza `unicorn mcp`, envía por stdin `initialize`, `notifications/initialized`, `tools/list` y `tools/call`, y lee las respuestas JSON-RPC línea por línea;
  - usa `UNICORN_SESSION` y `UNICORN_INDEX_DIR` aislados, como el helper `unicorn()` de `tests/search.rs`;
  - sin config, comprueba que `tools/list` devuelve 4 herramientas y que su texto no contiene `semantic`, `hybrid`, `potion` ni `qwen` (sin distinguir mayúsculas);
  - comprueba que `search` con `{"query":"layer opacity","path":"tests/fixtures/basic"}` (ruta ajustada al cwd del test) devuelve el mismo texto que `unicorn search "layer opacity" --path …` con el mismo cwd y una sesión distinta;
  - comprueba que repetir el `search` por MCP devuelve `OFFSET:` mayor que 0, o `STATUS: empty` si no hay más resultados;
  - comprueba que `status` funciona sin índice.
- [x] README: sección "MCP" con el registro en Claude Code (`claude mcp add unicorn -- unicorn mcp`), Codex (`~/.codex/config.toml`, `[mcp_servers.unicorn]`) y Copilot en VS Code (`.vscode/mcp.json`). Aclarar que la skill es independiente.
- [x] Revisar cuánto cambia el tamaño del binario release por defecto, con una medición de antes y después.

## Aceptación

- Checks obligatorios, verificados por el agente:
  - `cargo fmt --all --check`;
  - `cargo clippy --workspace --all-targets`, limpio con los features por defecto y con `--features embeddings`;
  - `cargo test --workspace`: todos los tests existentes pasan sin modificarse, más los nuevos de MCP.
- Prueba manual a cargo del usuario: `claude mcp add unicorn -- unicorn mcp` en un proyecto y, en Claude Code, pedir una búsqueda. Resultado esperado: la herramienta `search` de unicorn responde con fragmentos.

## Continuación

- Owner: ejecutor litespec-medium, intento 1 (2026-11-28).
- Evidencia (2026-11-28):
  - `main.rs`: `search`, `map`, `status_cmd`, `index_cmd` y `eval` devuelven `Result<String>`; nueva `run(Cli)` compartida; `main` imprime. Subcomando `Mcp`.
  - `mcp.rs`: `ServerHandler` de rmcp 3.12 escrito a mano (sin macros ni schemars propios) porque las descripciones y el enum de `mode` dependen del motor; argv + `Cli::try_parse_from` + `spawn_blocking`; errores como `isError`; sesión `mcp-<pid>-<ts>` si falta `UNICORN_SESSION`.
  - Dependencias de `unicorn-cli`: `rmcp` (server, transport-io), `tokio` (rt), `serde`.
  - Test `crates/unicorn-cli/tests/mcp.rs`: 3 pruebas (lista de 4 herramientas sin palabras de motor, paridad con la CLI y repetición, status sin índice y error de modo).
  - README: sección "MCP".
  - Checks: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets` y con `--features embeddings` limpios; `cargo test --workspace` pasa (3 nuevos, existentes sin modificar).
  - Binario release por defecto: 16 022 528 B antes, 18 760 704 B después (+2,74 MB, +17 %).
- Revisión del principal (2026-11-28):
  - Revisé `mcp.rs`; la paridad la da el argv que parsea clap.
  - Corregí `serverInfo`: decía `rmcp 3.12.0` y ahora dice `unicorn` con la versión del paquete (`with_server_info`).
  - Repetí los checks: fmt y clippy limpios, `cargo test -p unicorn-cli` OK.
  - Hice un handshake manual por stdio (`initialize` + `tools/call search` sobre `crates`): devuelve el texto compact esperado.
- Hallazgo previo, del paso 14 de unicorn-mvp, fuera de este alcance: sin índice, `state_dir` crea `.unicorn/` (`memory.db`) dentro del `path` buscado. Por MCP, la IA pasa subrutas con frecuencia, y en este repo apareció `crates/.unicorn`, que rompió `members = ["crates/*"]`. Lo borré. Resuelto por decisión del usuario (2026-11-28: "carpeta temporal… dentro de $HOME/unicorn… tmp/, no ensucia el proyecto"). Cambios:
  - Sin índice, `index::state_dir` usa `index::temp_state_dir()`: `~/.unicorn/tmp` (`USERPROFILE` en Windows, `HOME` en el resto). Si no hay home, usa la temporal del sistema.
  - Con índice, sigue junto a `index.db`.
  - `memory::key_of` incluye el cwd absoluto, porque el estado ahora puede compartirse entre proyectos.
  - Test nuevo `search_without_index_keeps_state_out_of_the_project`. Checks: fmt; clippy, por defecto y con `--features embeddings`; tests 146 core + 45 integración + 3 MCP, OK.
  - Docs actualizados: README, `.litespec/docs/busqueda.md` y `semantica.md`.
- Prueba en Claude Code, hecha por el principal a pedido del usuario (2026-11-28). Claude Code 2.1.332 en modo no interactivo (`claude -p`, Sonnet), con `--mcp-config` temporal y `--strict-mcp-config`, sin tocar la configuración del usuario. Herramientas permitidas: solo las de unicorn. Binario release copiado a un `bin/` temporal con su `config.toml`. Repo: unicorn.
  - Sin motor: conectó y vio las 4 herramientas. Resolvió "repetir la búsqueda = siguiente página y clave" con 3 `search` (texto → texto con include → `ROUTE: symbol` `key_of`). Respuesta correcta con citas; 5 turnos, 14 s.
  - Con potion: pregunta conceptual (tope de tiempo del modelo). La IA eligió `mode: hybrid` sola, con 2 `search`. Respuesta correcta con citas; 4 turnos, 13 s.
  - `tools/list` por motor, con el binario `--features embeddings`:
    - `none`: enum `auto|symbol|regex`; no se menciona ningún motor.
    - `potion`: agrega `semantic` y `hybrid`; nombra potion y no qwen ni el reranker.
    - `qwen`: agrega `semantic` y `hybrid`; nombra qwen y no potion.
  - Después de las corridas, no hay ningún `.unicorn/` en el repo; el estado quedó en `~/.unicorn/tmp/` (`memory.db` y `semantic.db`).
- Pendiente fuera de alcance, para el instalador: con `cargo install`, `installation_home()` resuelve a `~/.cargo`, donde ya existe el `config.toml` de cargo.

Executed: executor-then-principal; corrections: 0.
Docs: cli — `unicorn mcp` (stdio, rmcp 3.12) expone `search`, `map`, `status` e `index`. Los parámetros se convierten en argv de la CLI, así la salida es idéntica. El enum de `mode` y las descripciones dependen del motor instalado: sin motor no mencionan semantic, hybrid, potion ni qwen. El binario crece +17 %.
