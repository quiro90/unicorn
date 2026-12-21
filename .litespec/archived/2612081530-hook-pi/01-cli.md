# 01 — `--agent pi` en el CLI

- `hook.rs`: `Agent::Pi`, con el formato de Claude Code y **los nombres de herramienta de Pi** (la extensión no traduce: más simple y sin una tabla que mantener en dos lugares).
  - `pre-tool`: reescribe `bash` (bash también en Windows: Git Bash, como el `Bash` de Claude) y `powershell`; niega `grep`, `find` y `ls` nativos con su comando de Unicorn (`native_search`).
  - `post-tool`: `bash`/`powershell`, `tool_response.stdout` y `persistedOutputPath` (el `details.fullOutputPath` de Pi); responde `updatedToolOutput`, como Claude Code.
  - `session-start`: igual que los demás.
- `agent.rs` **sin cambios**: Pi es un proceso `node` que vive toda la sesión; tanto el hook (lo lanza la extensión) como un `unicorn` desde su terminal suben hasta él.
- Test: `pi_uses_its_own_tool_names`.

Estado: done.
