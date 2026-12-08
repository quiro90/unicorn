# 01 — Zed, DAEX y Pi en la tabla de clientes

- `clients.go`: `ADE` pasa a `DAEX`; Zed, DAEX y Pi con `UserSkills: ".agents/skills"`, sin hook.
- Campo `detectDir`: la carpeta que delata al cliente cuando la de sus skills es compartida, resuelta con la variable del cliente (Pi: `~/.pi/agent` o `PI_CODING_AGENT_DIR`).
- `clientDetected` (corregido tras la revisión del 2026-12-08): los clientes con perfiles (Claude Code, Codex, MiniMax) se detectan por cualquiera de sus perfiles; los que comparten carpeta, por `detectDir`; el resto, por su carpeta de skills. Así `~/.agents` no marca a nadie.
- Test: con `~/.agents` y sin las carpetas propias, ninguno de los tres se detecta; con la propia, sí.
