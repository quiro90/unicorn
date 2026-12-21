# unicorn-mcp — Servidor MCP local

Estado: **done** (archivado 2026-11-28). Explore: **confirmado**. Implementación autorizada (usuario, 2026-11-28: "Sí, propón e implementa").

## Objetivo

Que un agente (Claude Code, Codex, GitHub Copilot u opencode) use Unicorn como herramientas MCP nativas además de por la CLI y la skill. El usuario lo pidió el 2026-11-28 ("MCP es necesario, además de la skill debería existir MCP").

Es el primero de tres cambios: MCP → instalador → publicación. Ver `.litespec/docs/index.md`.

**Fuera de alcance:**
- El instalador y la escritura de `config.toml`.
- Un transporte remoto (HTTP).
- `eval` vía MCP.

## Continuidad

`extend`: se agrega el subcomando `unicorn mcp`. Las funciones de comando de `main.rs` pasan a devolver texto, así la CLI y el MCP comparten el mismo flujo. Compatibilidad **required** con lo siguiente:
- los flags y la salida compact y JSON de `search`, `map`, `index` y `status`;
- `schema_version`;
- `config.toml`;
- la skill.

## Hechos verificados

- **Núcleo como biblioteca:** `unicorn-core` exporta `retrieve`, `build_context`, `render_compact`/`render_json`, `build_map`, `index::*` y `neural::{retrieve, semantic_status}`.
- **Flujo actual de búsqueda** (`crates/unicorn-cli/src/main.rs` `search`, líneas 284–301):
  1. `neural::retrieve`;
  2. `Memory::open` y `record` (repetir la misma búsqueda entrega lo siguiente);
  3. `retrieved.skip(offset)`;
  4. `build_context`.

  `build_query` (líneas 310–345) arma `Query` a partir de los flags. El MCP necesita este mismo flujo.
- **Motor semántico:** se elige en `<home>/config.toml` (`neural.rs`); `semantic_status()` informa `qwen|potion|none`.
- **SDK MCP para Rust:** `rmcp` 3.12.0 en crates.io (oficial, "Rust SDK for Model Context Protocol"). Usa tokio. La carga de modelos y la búsqueda son síncronas y deben ir en `spawn_blocking`.
- **Repetición de búsquedas:** la memoria se separa con `UNICORN_SESSION`. Cada proceso MCP es una sesión de agente.

## Decisiones (usuario, 2026-11-28)

1. **Entrega:** subcomando `unicorn mcp` en el mismo binario, con transporte stdio. Se registra con `claude mcp add unicorn -- unicorn mcp`, y de forma equivalente en Codex y Copilot.
2. **Herramientas:** `search`, `map`, `status` e `index`, con los mismos parámetros que la CLI. `eval` no se expone. `index` permite que la IA cree o actualice `.unicorn/` cuando `status` informa archivos desactualizados.
3. **Skill:** independiente del MCP. La guía esencial va en las descripciones de las herramientas MCP; la skill sigue igual para quien use la CLI. El instalador deja elegir una, la otra o ambas.

## Decisiones técnicas

- **Flujo compartido** (fijado en Propose): el MCP vive en `unicorn-cli`.
  - Convierte sus parámetros en un argv de la CLI y lo parsea con clap, igual que `eval` con `SearchOnly`.
  - Llama a las mismas funciones de comando que la CLI.
  - Garantiza los mismos defaults sin mover código a `unicorn-core`.
- **Salida de herramientas:** el render compact como texto, el mismo que lee la skill. JSON solo si se pide `format: "json"`.
- **Descripciones según el motor:** si `semantic_status()` es `none`, el parámetro `mode` no ofrece `semantic` ni `hybrid` y la descripción no menciona motores. Si hay un motor, se menciona solo ese. Esto cumple el pedido del usuario de que "si no se descarga, la IA no debe ni enterarse".
- **Raíz del proyecto:** `path` por defecto es el directorio de trabajo del proceso MCP, que es el del cliente. Las rutas de salida son relativas a él, como en la CLI.
- **Sesión:** un id por proceso para la memoria de búsqueda, salvo que el entorno defina `UNICORN_SESSION`.
- **Feature:** el MCP va en el build por defecto, sin depender de `embeddings`. Hay que revisar cuánto suman tokio y `rmcp` al tamaño del binario.

- **Estado sin índice** (usuario, 2026-11-28): la memoria y la caché semántica van a `~/.unicorn/tmp/`, nunca al proyecto. Así no se crean `.unicorn/` en las subcarpetas que busca la IA. Corrige el paso 14 de unicorn-mvp; el detalle está en el paso 01.

## Aceptación

- `unicorn mcp` responde por stdio: `initialize`, `tools/list` (4 herramientas) y `tools/call` de cada una. Se verifica con un test de integración que envía JSON-RPC por stdio.
- `search` por MCP devuelve el mismo texto que `unicorn search` con los mismos parámetros. Repetirla devuelve la página siguiente.
- Con `semantic = "none"` o sin config, `tools/list` no menciona `semantic`, `hybrid`, potion ni Qwen.
- La salida de la CLI no cambia: los tests existentes pasan sin modificarse.
- Demo manual en Claude Code, que hará el usuario u otro agente: registrar el servidor con `claude mcp add` y resolver una búsqueda.
- README: sección MCP con cómo registrarlo en Claude Code, Codex y Copilot.

## Riesgo de frontera

Si el MCP construye `Query` por su cuenta, puede apartarse en silencio de la CLI, por ejemplo olvidando los sinónimos por defecto o `min_score`. Se detecta con el test que compara la salida MCP con la de `unicorn search` en el fixture `tests/fixtures/basic`; por ejemplo, la consulta `layer opacity` debe dar el mismo texto.

## Acuerdo Explore

- Solicitud del usuario, 2026-11-28: "Una vez que archivemos yo haría el MCP primero… (local si es posible), luego el INSTALADOR que empaqueta el skill, el MCP y el unicorn".
- Respuestas del usuario, el mismo día: subcomando `unicorn mcp`; herramientas `search`, `map`, `status` e `index`; skill independiente.
- Autorizaciones: implementación autorizada por el usuario el 2026-11-28 ("Sí, propón e implementa"). Archivo autorizado por el usuario el 2026-11-28 ("ya podríamos archivar este spec").

## Índice de pasos

| Paso | Prerrequisitos | Estado |
|---|---|---|
| [01 — Servidor MCP `unicorn mcp`](01-servidor-mcp.md) | ninguno | done |

## Cierre

- **Verificación:**
  - fmt y clippy limpios, por defecto y con `--features embeddings`;
  - `cargo test --workspace`: 146 core + 45 integración + 3 MCP, todos OK;
  - prueba en Claude Code hecha por el principal, con y sin potion;
  - `tools/list` revisado para cada motor. Detalle en el paso 01.
- **Exclusión registrada:** Codex y Copilot sin probar; el usuario los probará después.
- **Docs vivos:**
  - `.litespec/docs/cli.md`: MCP y estado sin índice;
  - `.litespec/docs/index.md`: próximos cambios;
  - `busqueda.md` y `semantica.md`: `~/.unicorn/tmp`.
