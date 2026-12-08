# Manager · Zed, DAEX y Pi con la carpeta compartida de skills

Estado del cambio: **done** (2026-12-08). Archivo autorizado el 2026-12-08 («archiva los spec…»). La prueba manual en la ventana del Manager queda en los pendientes de [index.md](../../docs/index.md#pendientes-abiertos). Implementación autorizada por el usuario el 2026-12-08 («ok habilitemos Zed, cambiemos a ADE por DAEX… también me gustaría añadirlo [Pi] como soporte»).

## Objetivo

Que el Manager deje activar Zed, DAEX (antes ADE) y Pi. Los tres leen skills de usuario en `~/.agents/skills`, la carpeta que ya usa Codex. Elegir o desmarcar uno no debe cambiar lo que ven los demás que comparten esa carpeta.

Fuera de alcance: el hook de Pi, que se hizo en [hook-pi](../2612081530-hook-pi/spec.md).

## Fuentes (2026-12-08)

| Cliente | Skills de usuario | Carpeta propia (detección) | Hooks |
|---|---|---|---|
| Zed | `~/.agents/skills` ([zed.dev/docs/ai/skills](https://zed.dev/docs/ai/skills); confirmado por el usuario) | configuración de la app: `%APPDATA%\Zed`, `~/.config/zed` | no |
| DAEX (ex ADE, `arul28/DAEX`) | `~/{.cursor,.claude,.agents,.daex,.ade,.codex}/skills` (`apps/desktop/src/shared/agentSkillRoots.ts`) | `~/.daex` (`adeDirNames.ts`) | no |
| Pi (`earendil-works/pi`) | `~/.pi/agent/skills` y `~/.agents/skills` (`packages/coding-agent/docs/skills.md`) | `~/.pi` | extensiones TS con `tool_call` (pueden bloquear o cambiar `input.command`) y `session_start` |

## Diagnóstico

| Dónde | Problema |
|---|---|
| `clients.go` | Zed y ADE sin carpeta: la ventana los muestra «sin ruta de skill» y no deja activarlos. ADE se llama DAEX |
| `clientDetected` | Detecta por la primera carpeta de `UserSkills`: con `.agents/skills`, todo cliente que la comparte se vería detectado solo porque existe `~/.agents` |
| `registry.go` | El registro usa el archivo como clave y anota un solo cliente: con Codex y Zed elegidos queda solo Codex, y al reabrir la ventana Zed aparece desmarcado. Al desmarcar Codex con Zed elegido, la entrada de Codex sigue y Codex aparece marcado |

## Pasos

| Paso | Qué | Estado |
|---|---|---|
| [01](01-clientes.md) | Zed, DAEX y Pi en la tabla, con carpeta de detección propia | done |
| [02](02-registro-compartido.md) | Registro por cliente y archivo; la poda olvida al cliente desmarcado y borra el archivo solo si ningún elegido lo usa | done |
| [03](03-docs.md) | Doc del instalador y tests | done |
