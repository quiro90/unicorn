# 00 — Confirmar formatos y supuestos

Antes de escribir código se confirma cada supuesto del diseño con la documentación oficial o el código fuente (rama principal de `NousResearch/hermes-agent` y de `openclaw/openclaw`). Se anota la fuente y la fecha. Leer el código en la web no requiere permiso. **Instalar** Hermes u OpenClaw para probar, sí: se pregunta antes, con nombre, origen y tamaño.

Si un punto contradice el diseño, se **pregunta a la persona** antes de cambiar el spec (AGENTS.md: dudas técnicas). No se decide en silencio.

## Hermes

1. **Payload de `pre_tool_call`** (hook de shell): campos exactos (`tool_name`, `tool_input`, `cwd`, `session_id`, `extra`). ¿Acepta `{"action":"modify","args":…}` desde un hook de *shell* o solo desde plugins? ¿`args` reemplaza la entrada o la fusiona por arriba? ¿Qué forma de negación se muestra mejor al modelo (`action: block` + `message`, o `decision: block` + `reason`)?
2. **Post-tool:**
   - ¿`transform_terminal_output` recibe el comando y la salida completa?
   - ¿Qué responde un hook de shell para reemplazarla (`{"result": …}` o un string JSON) y desde qué versión funciona (NousResearch/hermes-agent#67939, #129284)?
   - ¿Hay un código de salida o un error que no conviene achicar?
   - Si no se puede, se usa `transform_tool_result` con `matcher`. Si ninguno de los dos sirve, Hermes queda sin post-tool.
3. **`pre_llm_call`:**
   - ¿El payload trae `is_first_turn`?
   - ¿`{"context": …}` se agrega al mensaje del usuario solo en ese turno?
   - ¿Repetirlo rompe la caché del prompt?
4. **Comando del hook:** `shlex.split` en modo POSIX, sin shell. Confirmar comillas y barras de una ruta Windows con espacios. Confirmar también si el comando puede ser un `.exe` sin shebang.
5. **Backend de `terminal`:** ¿el payload dice el backend (`local`, `docker`, `ssh`…)? Si no lo dice, ¿se puede leer `terminal.backend` del `config.yaml` del perfil al instalar? Con un backend que no es `local` el hook **no** reescribe. Hay que decidir dónde se sabe eso: en el hook, si el payload lo trae; si no, en el Manager, que lo avisa. Lo que se encuentre se pregunta.
6. **Windows:** ¿Hermes corre nativo? ¿Qué shell usa `terminal` en Windows (bash, PowerShell, cmd)? Eso define `Agent::shell` para Hermes.
7. **Perfiles:**
   - Confirmar que existen `~/.hermes/profiles/<n>/config.yaml`, que existe `HERMES_HOME`, y si `profiles/` puede moverse.
   - Confirmar que el allowlist es **por perfil**: `profiles/<n>/shell-hooks-allowlist.json`.
8. **Skills:** confirmar que existe `<perfil>/skills/<nombre>/SKILL.md` y si hace falta una categoría intermedia (algunos ejemplos usan `skills/<categoría>/<nombre>/`).
9. **Variable de sesión:** ¿Hermes exporta algún ID de sesión al entorno de `terminal`?

## OpenClaw

1. **Carga del plugin:**
   - ¿Un directorio `<estado>/extensions/unicorn/` con `openclaw.plugin.json` e `index.ts` se carga solo, o necesita `plugins.entries.unicorn.enabled` o `plugins.allow`?
   - ¿Qué campos mínimos pide el manifiesto?
   - ¿`index.ts` lo carga jiti, o hace falta `.js`/`package.json`?
   - ¿Pide `hooks.allowPromptInjection` para `before_prompt_build`?
   - Esto define D3.
2. **`before_tool_call`:**
   - Firma del evento: `toolName`, `params` y el contexto (`cwd`, `sessionId`, `agentId`).
   - Si `params` devuelto reemplaza la entrada de `exec`.
   - Si el handler puede ser `async` y esperar a un `spawn` (hay un aviso de que algunos hooks ignoran el resultado de un handler `async`).
   - Cómo cortar al abortar (`AbortSignal`).
3. **Bug de RTK (rtk-ai/rtk#1717):** leer la causa y la versión que lo resolvió. Si `exec` no pasa por `before_tool_call` en alguna ruta (por ejemplo, el arnés de Codex), se anota como límite.
4. **Post-tool (D4):** confirmar si `after_tool_call`, `tool_result_persist` u otro punto cambian lo que el modelo ve en la misma corrida (openclaw/openclaw#164355).
5. **`exec.host`:** cómo saber si el comando corre en el gateway local o en `sandbox`/`node`/worker. Si no se puede saber, no se reescribe con sandbox activo. Se pregunta.
6. **Perfiles:** confirmar `~/.openclaw-<n>/openclaw.json`, `OPENCLAW_STATE_DIR` y `OPENCLAW_CONFIG_PATH`. Confirmar también si los plugins y skills de cada perfil viven en su carpeta de estado.
7. **Herramientas:** nombres y parámetros de `exec` (`command`, `workdir`), `grep`, `find`, `ls`, `web_search` (`query`) y `web_fetch` (`url`), y si `grep`/`find`/`ls` vienen activas. ¿En Windows `exec` corre bash o PowerShell?
8. **Variable de sesión:** ¿OpenClaw exporta `OPENCLAW_SESSION_*` o similar al entorno de `exec`?

## Resultado (2026-12-11)

### Hermes

Fuente: `agent/shell_hooks.py` y `hermes_cli/_subprocess_compat.py` en `main`; doc `user-guide/windows-native`.

1. **Payload:** stdin `{hook_event_name, tool_name, tool_input, session_id, cwd, profile, extra}`. Todo argumento que no es `tool_name`, `args` ni `session_id` va a `extra`.
   - **Modify:** acepta los dos dialectos. `{"action":"modify","args":…}` y `{"decision":"modify","tool_input":…}` dan lo mismo, y la entrada se fusiona por arriba de la original.
   - **Block:** `{"decision":"block","reason":…}` (o `action`/`message`). Se usa el dialecto `decision`/`tool_input`/`reason`, que es el más cercano a Claude.
2. **Post-tool: no es posible con hooks de shell.** `_RESPONSE_PARSERS` solo interpreta `pre_tool_call`, `pre_verify` y `pre_llm_call`. Cualquier otro evento (también `transform_*`) solo devuelve `{"context": …}`, así que un hook de shell no reemplaza la salida. **Hermes queda sin post-tool**, como prevé este paso.
3. **`pre_llm_call`:** responde `{"context": …}`, que se agrega al mensaje del usuario. `is_first_turn` llega en **`extra.is_first_turn`**, no arriba.
4. **Comando:** `split_command_line`. En POSIX es `shlex.split`. En Windows es `shlex.split(posix=False)` y quita una capa de comillas, así que una ruta Windows entre comillas dobles sirve. La ruta va con `/` y entre `"` si tiene espacios, lo que es válido en los dos sistemas.
5. **Backend:** el payload no lo trae. El Manager lee `terminal.backend` del `config.yaml` del perfil al instalar. Si no es `local` (o falta), no registra `pre_tool_call` y avisa. Lo decidió la persona el 2026-12-11.
6. **Windows:** Hermes corre nativo. `terminal` usa **Git Bash** también en Windows, así que es `Shell::Posix` siempre.
7. **Perfiles:** confirmado `~/.hermes/profiles/<n>/` con su `config.yaml`, y `HERMES_HOME`. El allowlist es por perfil, porque se resuelve con `get_hermes_home()`.
8. **Skills:** `<perfil>/skills/<nombre>/SKILL.md`. La categoría es opcional.
9. **Variable de sesión:** no se encontró ninguna documentada. Queda como límite.

### OpenClaw

Fuente: docs `tools/plugin`, `plugins/hooks`, `plugins/hooks/tool-policy`, `tools/exec`; rtk-ai/rtk#1717.

1. **Carga:** con `plugins.allow` vacío, los plugins descubiertos *pueden* cargarse solos. Si hay allowlist, tienen que estar en ella. Un plugin solo de hooks declara `activation.onCapabilities: ["hook"]`. **D3 queda en la opción (b):** se escribe la carpeta y se corre `openclaw [--profile n] plugins enable unicorn`; si falla o `openclaw` no está, aparece un `NextStep` con el comando.
2. **`before_tool_call`:** el evento trae `toolName` y `params`. Devolver `{ params }` reescribe y `{ block: true, blockReason }` niega. `ctx` trae `agentId`, `sessionKey` y `runId`, pero son opcionales. Se usa `export default function register(api)`, que es la forma que usa RTK, sin importar el SDK. El `cwd` sale de `params.workdir`, o si no del `cwd` del proceso.
3. **Bug de RTK:** su manifiesto no declaraba `activation.onCapabilities: ["hook"]`. La documentación lo exige para plugins solo de hooks. El nuestro lo declara.
4. **Post-tool (D4):** no hay un punto documentado que cambie lo que ve el modelo en la misma corrida (#164355). **OpenClaw queda sin post-tool.**
5. **`exec.host`:** con `host` `sandbox` o `node` explícito, no se reescribe. Con `auto` o sin `host` se reescribe; si hay un sandbox activo es un límite documentado. Lo decidió la persona el 2026-12-11.
6. **Perfiles:** `~/.openclaw-<n>/`, `OPENCLAW_STATE_DIR` y `OPENCLAW_CONFIG_PATH` confirmados.
7. **Guía:** `before_prompt_build` en un plugin que no viene con OpenClaw pide `plugins.entries.unicorn.hooks.allowConversationAccess: true`. **La da la persona**, igual que D1 (decidido el 2026-12-11): el aviso muestra `openclaw config set plugins.entries.unicorn.hooks.allowConversationAccess true`. Sin ese permiso, la reescritura funciona igual.
8. **Shell de `exec` en Windows:** no está documentado; queda en `Shell::Unknown`, el valor por defecto. **Variable de sesión:** no se encontró. Queda como límite.

Estado: done.
