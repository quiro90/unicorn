# 02 — La extensión `unicorn.ts`

Plantilla `installer/pi_extension.ts` (embebida con `go:embed`, en inglés como la skill: se instala en el equipo de cada persona). El Manager reemplaza `__UNICORN_BIN__` por la ruta del binario como texto JSON.

- Primera línea: la marca (`// unicorn: Pi extension written by Unicorn Manager`).
- `tool_call` (`bash`, `powershell`, `grep`, `find`, `ls`) → `pre-tool`: `updatedInput.command` cambia `event.input.command` (solo en terminales); `deny` devuelve `{ block: true, reason }`.
- `tool_result` (`bash`, `powershell`, sin error, solo texto) → `post-tool` con `persistedOutputPath` si Pi guardó la salida: `updatedToolOutput.stdout` reemplaza `content`.
- `session_start` pide la guía; `before_agent_start` la agrega al `systemPrompt`.
- `spawn` sin shell, `windowsHide`, `ctx.signal`, tope de 5 s; cualquier falla resuelve `undefined` y la herramienta sigue igual. No importa nada de Pi.
- Test en Go: `TestPiExtensionHasTheBinaryAndTheEvents`.
- **Desvío:** el test con `node` y un `unicorn` falso no se agregó (en Windows `spawn` sin shell no lanza un `.cmd`, y un binario falso compilado en el test es más código que lo que prueba). En su lugar, prueba manual del 2026-12-08 con un Pi simulado en Node 26 y el binario de debug: guía en el prompt, `rg -n decode crates | head -5` → `unicorn rg -n decode crates`, `cargo build && rg x` intacto, `grep` bloqueado con `unicorn rg -n decode -g '*.rs'`, `read` intacto, una salida de 386.519 caracteres → 2.964, y con el binario ausente el comando queda igual.

Estado: done.
