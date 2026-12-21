# hook: decidir sin conocer el formato de cada agente

Estado del cambio: **done** (2026-12-09).

## Objetivo

Separar en el hook (`crates/unicorn-cli/src/hook.rs`) **qué** se responde de **cómo** se escribe para cada agente. Hoy los formatos JSON están repartidos entre `deny`, `deny_for`, el `match` final de `pre_tool`, `post_tool_answer` y `session_start`, y `answer_kind` vuelve a leer ese JSON para adivinar el tipo que ya sabía quien decidió: el formato está en dos lugares y, si cambia en uno, el registro miente sin avisar.

Fuera de alcance: cambiar qué decide el hook, el JSON que recibe cada agente, el registro `dev-log` (mismos eventos y campos), los nombres de herramientas o la lista de agentes.

## Pedido y acuerdo (Explore confirmado, 2026-12-09)

- El usuario cuestionó `answer_kind` en la revisión de dev-log (`archived/2612091622-dev-log`) y pidió mejorarlo: «IMPORTANTE respetar las responsabilidades únicas, evitar duplicidad… hazlo».
- Matiz del usuario: código y arquitectura limpios «sin sobre exagerar o complejizar», en la medida en que se pueda. Por eso: un `enum` y `match` (lo idiomático en Rust), sin trait ni un tipo por agente; casi todos comparten el formato de Claude.
- Autorizaciones: implementación autorizada el 2026-12-09 («hazlo»). Archivo: no autorizado.

## Decisiones

- **`Answer` (nuevo):** lo que el hook responde sin formato: `Deny(motivo)`, `Rewrite(tool_input)`, `Context(texto)`, `Replace { response, text }`. `Answer::kind()` da el tipo para el registro; `answer_kind` desaparece.
- **`Agent::render(Answer) -> Option<Value>`:** el único lugar con el JSON de cada agente. `None` = el agente no admite esa respuesta, y eso se vuelve `Pass::Unsupported` en un solo lugar (`hook::render`). Reemplaza `deny`, `deny_for`, `post_tool_answer` y los `json!` de `pre_tool` y `session_start`.
- **`Agent::shell(tool)`:** qué shell es la herramienta de terminal de cada agente (hoy dentro de `pre_tool`).
- **Archivos, una razón para cambiar cada uno:**
  - `hook/mod.rs`: entrada, flujo (`respond_to`, `pre_tool`, `post_tool_main`, `session_start`), `Pass`/`Decision` y `answer` (único que registra y escribe stdout).
  - `hook/agent.rs` (nuevo): el protocolo de cada agente: `Agent`, `SHELL_TOOLS`, `Answer`, `render`, `shell`, y la lectura del evento post-ejecución (`ShellRun`, `shell_run`, `read_full`).
  - `hook/tools.rs` (nuevo): las herramientas nativas que se niegan y su comando de Unicorn (`opaque_read`, `native_search`, `web_replacement`, `quote`), con una sola entrada `tools::denial` que devuelve el motivo completo. Hoy `web_replacement` devuelve el comando y `pre_tool` arma el motivo, y `NativeSearch::replacement` ya lo devuelve armado.
  - `hook/tests.rs` (nuevo): los tests que hoy están al final de `hook.rs`.
- **Continuidad:** `preserve` el JSON de cada agente (incluido `session-start` para todos), los motivos `Pass`, los eventos y campos de `dev-log` (`decision.kind` sigue siendo `pass`/`deny`/`rewrite`/`context`/`replace`). `replace` `answer_kind`, `deny`, `deny_for` y `post_tool_answer`. Compatibilidad: `required` para la salida al agente; los tests existentes del hook comparan esa salida.

## Paso único

Tareas:
- [x] `Answer`, `Agent::render` y `Agent::shell` en `hook/agent.rs`; `pre_tool`, `post_tool_main` y `session_start` devuelven `Answer`.
- [x] `tools::denial` en `hook/tools.rs`.
- [x] Mover los tests a `hook/tests.rs`; `answers_are_named_by_kind` pasa a probar `Answer::kind` a través de `respond_to`.
- [x] Docs: `.litespec/docs/hook.md` (dónde vive el formato de cada agente).

Aceptación:
- Sin cambios en los tests de salida del hook (`each_agent_gets_its_format`, los de deny y web, Pi, post-tool) ni en `tests/cli.rs`.
- Ningún `json!` con formato de agente fuera de `agent.rs`; no queda `answer_kind`.
- Verificación: `cargo fmt --all --check`; clippy del workspace sin y con `unicorn-cli/dev-log,unicorn-cli/dev-pace`; `cargo test --workspace` sin y con esas features.

Resultado (2026-12-09):
- `hook.rs` pasó a `hook/mod.rs` (entrada y flujo), `hook/agent.rs` (protocolo: `Agent`, `Answer`, `render`, `shell`, `ShellRun`/`shell_run`), `hook/tools.rs` (`denial` y las herramientas nativas) y `hook/tests.rs`. Ya no existen `answer_kind`, `deny`, `deny_for` ni `post_tool_answer`; ningún `json!` de formato fuera de `agent.rs`.
- Tests: solo cambiaron las dos llamadas a `post_tool_answer` (ahora `Agent::render(ran.replaced_by(..))`) y `answers_are_named_by_kind` (tipo desde `respond_to`, y `Replace` sin formato en Codex). Los de salida JSON y `tests/cli.rs` quedan iguales y pasan.
- Verificación: fmt ok; clippy del workspace sin y con `dev-log,dev-pace` ok; tests sin features (núcleo 570, CLI 32 + 14) y con ellas (núcleo 579, CLI 32 + 15), todo ok.

Docs: hook.md — sección «Qué y cómo, separados» (`Answer` en `mod.rs`, formato solo en `agent.rs::render`, `tools::denial`) y rutas `hook/…`.

## Cierre (2026-12-09)

- Archivo autorizado por el usuario («Sí, archivalo»). Verificación: la de Resultado (fmt, clippy y tests sin y con features, todo ok).
- Docs: `.litespec/docs/hook.md` actualizado (rutas `hook/…` y «Qué y cómo, separados»). Sin pendientes.
