# 04 Contrato del hook entre Go y Rust con test

Estado: done · Requiere: —

## Resultado

Si el Manager escribe en la configuración de un cliente un `unicorn hook <evento> --agent <nombre>` que el binario no reconoce, falla un test de `cargo test`. Hoy ese error es silencioso: el agente queda sin Unicorn y nadie lo nota.

## Hallazgos (árbol del 2026-12-09)

- **Lado Go:**
  - `installer/clients.go:54-90`: cada fila con hook declara `hookSpec{agent: "codex" | "claude" | "copilot" | "qoder" | "gemini" | "qwen" | "devin" | "pi"}`.
  - `installer/hooks.go:54-73`: los eventos son `arg: "pre-tool"`, `"post-tool"` y `"session-start"`.
  - `installer/hooks.go:108` (`hookCommand`): arma `"%s hook %s --agent %s"`.
  - `installer/pi_extension.ts:26`, `61`, `73` y `87`: Pi llama a `["hook", hook, "--agent", "pi"]` con `"session-start"`, `"pre-tool"` y `"post-tool"`.
- **Lado Rust:**
  - `unicorn-cli/src/hook/agent.rs:67-78` (`Agent::parse`): acepta `claude`, `codex`, `qwen`, `qoder`, `devin`, `gemini`, `copilot` y `pi`.
  - `hook/mod.rs::main`: reconoce `post-tool`; `respond_to` reconoce `session-start` y `pre-tool`.
- **Cada lado prueba solo su lista:** `hooks_test.go` del lado Go y `hook/tests.rs` del lado Rust. Ningún test compara las dos.
- **Por qué no se ve el error:** con un nombre desconocido, el hook responde `Pass::UnknownAgent`, que por diseño no imprime nada y sale con 0 (`hook/mod.rs`, «Nunca bloquea por un error propio»). Un error de tipeo en Go o un renombre en Rust deja el hook instalado sin hacer nada.
- **Precedente en el repo:** `run/mod.rs` ya hace `include_str!("../../../../skills/unicorn/SKILL.md")` y lo verifica en `every_command_in_the_skill_is_whitelisted`.

## Decisiones

- **Test nuevo** en `crates/unicorn-cli/src/hook/tests.rs`, `the_manager_writes_only_known_agents_and_events`. Usa `include_str!` sobre `installer/clients.go`, `installer/hooks.go` y `installer/pi_extension.ts`, con rutas relativas a `hook/` (`../../../../installer/…`). Comprueba:
  - todo `agent: "(\w+)"` de `clients.go` devuelve `Some` en `Agent::parse`;
  - todo `arg: "([a-z-]+)"` de `hooks.go` y todo `ask\(\s*"([a-z-]+)"` de `pi_extension.ts` está entre los eventos que maneja el hook (`pre-tool`, `post-tool`, `session-start`). El `\s*` hace falta porque en `pi_extension.ts:86-87` el evento `post-tool` va en la línea siguiente a `ask(`. Esa lista vive en el test, con un comentario que apunta a `main` y `respond_to`; no se agrega una constante de producción solo para el test;
  - cada regex encuentra al menos un resultado, así un cambio de formato en Go no deja pasar el test sin comprobar nada.
- **Solo en la dirección Go → Rust.** Que Rust acepte un nombre que Go no escribe no hace daño.
- **Descartado:** verificar que cada evento sea compatible con cada agente (por ejemplo, que Copilot solo tenga `post-tool`). Exigiría parsear las filas de Go como estructura y se volvería frágil. Hoy `hooks_test.go` cubre los eventos por cliente y `hook/tests.rs::answers_are_named_by_kind` cubre las respuestas por agente.
- **Sin spec ni docs nuevas aparte de una línea en `hook.md`.**

## Tareas

- [x] Test nuevo en `hook/tests.rs`, usando `regex`. Ya está en `[dev-dependencies]` de `crates/unicorn-cli/Cargo.toml:33`.
- [x] Docs `hook.md`: una línea que diga que los nombres de `--agent` y los eventos que escribe el Manager se verifican contra el binario en ese test.

## Aceptación

- Requerido: `cargo test -p unicorn-cli hook::` en verde.
- Prueba de que el test detecta el error (se hace a mano y se revierte, no se commitea):
  1. cambiar `agent: "qoder"` por `agent: "qodr"` en `clients.go` → el test falla y nombra `qodr`;
  2. cambiar `arg: "post-tool"` por `arg: "post_tool"` → el test falla.
- `crates/unicorn-cli/Cargo.toml` no tiene `publish`, y el crate no se empaqueta con `cargo package`. `unicorn-core` ya incluye `SKILL.md` desde fuera de su carpeta. Incluir archivos de `installer/` en un test no rompe la compilación de release.

## Resultado de checks

- Hecho el 2026-12-09: `cargo test -p unicorn-cli the_manager_writes` ok.
- **Prueba de que detecta errores** (a mano; los archivos se restauraron y `cmp` confirmó que quedaron idénticos):
  - `agent: "qodr"` → falla con `--agent qodr`;
  - `arg: "post_tool"` → falla con `evento post_tool`.
- **Desvío:** la regex de eventos era `[a-z-]+` y no captaba `post_tool`, así que el test pasaba sin comprobarlo. Las tres capturas pasaron a `[^"]+`, que toma cualquier texto entre comillas.

Docs: hook. `hook/tests.rs::the_manager_writes_only_known_agents_and_events` verifica, con `include_str!` sobre `clients.go`, `hooks.go` y `pi_extension.ts`, que cada `--agent` y cada evento que escribe el Manager los entienda el binario.
