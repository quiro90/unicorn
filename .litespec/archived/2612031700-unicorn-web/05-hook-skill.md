# 05 Hook y skill

**Estado:** done (2026-12-03); que la skill se instale siempre lo hace el paso 06.

**Resultado:** cualquier búsqueda o lectura web del agente termina en unicorn: con hook, sola; sin hook, porque la skill lo ordena. La skill está siempre.

## Contrato

- **Hook antes de la herramienta** (`crates/unicorn-cli/src/hook.rs`), para las herramientas web nativas confirmadas en el paso 00:
  - búsqueda web nativa (`WebSearch` y sus equivalentes) → se niega con el motivo `unicorn web "<consulta>"`;
  - lectura nativa de URL (`WebFetch`…) → se niega con `unicorn web <URL> "<prompt>"`;
  - el mismo mecanismo que hoy usan `Grep` y `Glob` en Claude Code (`deny` + `replacement`), extendido a otros agentes según su formato.
  - `curl`, `wget` e `iwr` en la terminal ya se reescriben (`run/wrap.rs`); no cambia.
  - Ante cualquier error: salida vacía y código 0, como hoy.
- **Matchers del instalador** (`installer/hooks.go`, `hookSpecs`): sumar las herramientas web de cada agente.
- **Unicorn decide, no la IA** (`run/web`): texto libre o pregunta → búsqueda (API + WSM); URL, `curl`, `iwr` → lectura. No hay flags de proveedor ni de síntesis.
- **Skill** (`skills/unicorn/SKILL.md`, también la guía de `run::guide()`):
  - la `description` ordena usar unicorn también para la web en vez de WebSearch/WebFetch y similares;
  - la sección Web queda con `unicorn web "pregunta"`, `unicorn web URL ["pregunta"]` y `unicorn curl URL`, sin fuentes ni nombres de API;
  - sigue en inglés y por debajo de 450 tokens (test `every_command_in_the_skill_is_whitelisted`).
- **La skill se instala siempre**, también en clientes con hook (lo hace el paso 06; aquí solo el texto).

## Tareas

- [x] Negación de las herramientas web nativas en `hook.rs`, por agente, con su formato.
- [x] Matchers nuevos en `hookSpecs`.
- [x] Skill y guía nuevas.
- [x] Tests: `WebSearch` con consulta → `deny` con `unicorn web "…"`; `WebFetch` con URL y prompt → `deny` con `unicorn web URL "…"`; entrada inválida → vacío y código 0; skill bajo 450 tokens.

## Aceptación

- `echo '{"tool_name":"WebSearch","tool_input":{"query":"rust 1.90 release"}}' | unicorn hook pre-tool --agent claude` niega con `unicorn web "rust 1.90 release"`.
- Tests de `hook.rs`, `wrap.rs` y de la skill en verde.

## Hecho

- `crates/unicorn-cli/src/hook.rs`, `web_replacement`: Claude Code `WebSearch` (`query`) → `deny` con `unicorn web '<consulta>'`; `WebFetch` (`url`, `prompt`) → `unicorn web <URL> '<prompt>'`; Gemini CLI `google_web_search` → `{"decision":"deny","reason":…}`; `web_fetch` → la primera URL del pedido y el resto como pregunta. Codex, Qwen, Qoder y Devin no se tocan (formato sin confirmar o no visible para el hook; paso 00): para ellos vale la skill. Sin consulta o sin URL: nada.
- `installer/hooks.go`: matcher de Claude Code `Bash|PowerShell|Grep|Glob|WebSearch|WebFetch`; de Gemini CLI `run_shell_command|google_web_search|web_fetch` (y sus tests).
- `skills/unicorn/SKILL.md` (también `run::guide()`): la `description` ordena usarla en lugar de `curl`, WebSearch y WebFetch; Web: `unicorn web "question"` (respuesta con fuentes y mejores páginas), `unicorn web URL ["question"]`, `unicorn curl URL`. Sin fuentes ni nombres de API. Bajo 450 tokens (test).
- README: el ejemplo de hook a mano con el matcher nuevo.
- Verificación: `cargo test --workspace` (18 del CLI, con `native_web_tools_are_denied_with_unicorn_web`) y `go test ./...` en verde.

Docs: cli (hook web: qué niega y con qué formato), instalador (matchers nuevos).
