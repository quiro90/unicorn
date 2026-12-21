# 00 Formatos de hook por cliente

**Estado:** done (2026-12-03).

**Resultado:** para cada cliente candidato, el formato exacto confirmado en su documentación oficial, o la decisión de dejarlo con skill.

## Contrato

Por cliente (Claude Code, Codex, Qwen Code, Qoder CLI, Devin Local, GitHub Copilot, Gemini CLI), anotar en "Hecho":

- archivo de usuario y de proyecto, y cómo se registra un hook (forma del JSON);
- nombre de la herramienta de terminal para el `matcher` (bash y PowerShell; en Windows);
- **antes de la herramienta:** campos de entrada (dónde viene el comando) y de salida para reescribirlo;
- **inicio de sesión:** si existe y con qué campo se agrega texto al contexto;
- requisitos: aprobación (`/hooks` de Codex), confianza del proyecto, modo restringido (Devin);
- comportamiento si el hook falla o responde mal (debe dejar pasar el comando original).

Un cliente sin reescritura confirmada en su documentación queda con skill (se anota el motivo).

## Fuentes de partida (2026-12-03)

- Claude Code: documentación de hooks de Claude Code.
- Codex: https://developers.openai.com/codex/hooks
- Qwen Code: https://qwenlm.github.io/qwen-code-docs/en/users/features/hooks/
- Qoder: https://docs.qoder.com/zh/extensions/hooks.md
- Devin: https://docs.devin.ai/cli/extensibility/hooks/overview
- Copilot CLI: https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-hooks-reference
- Gemini CLI: https://geminicli.com/docs/hooks/reference/
- Descartados por ahora: Cursor (https://cursor.com/docs/agent/hooks, sin reescritura documentada), Antigravity (https://antigravity.google/docs/hooks.md, solo allow/deny/ask), OpenCode (https://opencode.ai/docs/plugins/, plugin JS), Cline (https://docs.cline.bot/customization/hooks.md), Zed (sin hooks).

## Tareas

- [x] Leer cada documentación y llenar la tabla.
- [x] Actualizar la tabla "Hooks: qué se sabe" de `spec.md` con el resultado.

## Aceptación

- Ningún cliente pasa a hook sin el campo de reescritura confirmado en su documentación oficial.

## Hecho

Leído en la documentación oficial el 2026-12-03. "Familia" es el formato de salida de `unicorn hook`.

| Cliente | Archivo de usuario / proyecto | Herramienta de terminal | Reescritura (salida) | Inicio de sesión | Si el hook falla |
|---|---|---|---|---|---|
| Claude Code | `~/.claude/settings.json` / `.claude/settings.json` (`hooks.PreToolUse[].matcher + hooks[]`) | `Bash`, `PowerShell` | `hookSpecificOutput.permissionDecision: "allow"` + `updatedInput` (reemplaza la entrada entera: se copia `tool_input` y se cambia `command`) | `SessionStart`, `hookSpecificOutput.additionalContext` | sigue (salvo código 2) |
| Codex | `$CODEX_HOME/hooks.json` (`~/.codex/hooks.json`) / `.codex/hooks.json` (solo en proyectos de confianza) | `Bash` (también `exec_command`) | `permissionDecision: "allow"` + `updatedInput` con `command` (string); `updatedInput` solo vale con `allow` | `SessionStart`, `additionalContext` | código 2 bloquea; el resto no está documentado |
| Qwen Code | `~/.qwen/settings.json` / `.qwen/settings.json` | `run_shell_command` (acepta el alias `Bash`) | `hookSpecificOutput.updatedInput` (reemplaza la entrada entera) | `SessionStart`, `additionalContext` | sigue; los hooks de proyecto se aprueban (`~/.qwen/hookApprovals.json`) |
| Qoder | `~/.qoder/settings.json` / `.qoder/settings.json` | `Bash` (nativa `run_in_terminal`) | `hookSpecificOutput.updatedInput` | `SessionStart`, `additionalContext` | sigue; el tiempo agotado cuenta como allow |
| Devin | `~/.config/devin/config.json` (Windows `%APPDATA%\devin\config.json`), clave `hooks` / `.devin/hooks.v1.json` | `exec` | `hookSpecificOutput.updatedInput` (se fusiona) | `SessionStart`, `additionalContext` | sigue (salvo código 2); no corre en modo restringido |
| Gemini CLI | `~/.gemini/settings.json` / `.gemini/settings.json`, evento `BeforeTool` | `run_shell_command` | `hookSpecificOutput.tool_input` (se fusiona) | `SessionStart`, `additionalContext` | sigue; una salida que no es JSON cuenta como allow |

Notas:

- **Copilot queda con skill.** El campo de reescritura (`modifiedArgs`) solo aparece en un resumen, no textual. La documentación se contradice sobre si `toolArgs` es un string o un objeto y sobre si se usa la salida de `sessionStart`. Además, un código distinto de 0 **bloquea** la herramienta.
- **Devin también lee `~/.claude/settings.json` y `.claude/settings.json`.** Un hook de Claude puede correr en Devin con `tool_name: "exec"`. Por eso `unicorn hook` reconoce la herramienta de terminal por su nombre en cualquier familia (`Bash`, `PowerShell`, `exec`, `run_shell_command`, `bash`, `powershell`) y lee siempre `tool_input.command`. Solo cambia la forma de la salida.
- **Familias de salida:** `claude` (Claude Code, Codex, Qwen, Qoder, Devin: `permissionDecision: "allow"` + `updatedInput` con toda la entrada original y `command` cambiado; sirve tanto donde se reemplaza como donde se fusiona) y `gemini` (`hookSpecificOutput.tool_input`).
- **Inicio de sesión:** las seis usan `hookSpecificOutput.additionalContext` con `hookEventName: "SessionStart"`.
- **PowerShell:** solo Claude Code lo documenta como herramienta aparte (`PowerShell`). En los demás, en Windows, se ve recién en la prueba a mano (paso 06).
- **Cómo se ejecuta el comando del hook (paso 05):** Claude Code lo corre con `sh -c` (Git Bash en Windows) o con PowerShell si no hay Git Bash, y acepta la forma `args` (sin shell). Codex tiene `commandWindows`. Una ruta absoluta con espacios (`C:/Users/Juan Quiroga/…`) necesita comillas en sh y `&` en PowerShell. El paso 05 usa la forma sin shell donde exista y, si no, `unicorn` del PATH.
- **Aprobación:** Codex (`/hooks`, atado a un hash), Qwen (hooks de proyecto) y Gemini (hooks de proyecto con huella; si cambian, avisa).
- **Aviso:** la página de Gemini CLI dice que en algunos planes lo reemplazó Antigravity CLI (2026-06-18). Se mantiene en la tabla.

Fuentes leídas: code.claude.com/docs/en/hooks, learn.chatgpt.com/docs/hooks (redirigido desde developers.openai.com/codex/hooks), el `hooks.md` de qwen-code en GitHub, docs.qoder.com/extensions/hooks.md, docs.devin.ai/cli/extensibility/hooks (overview y lifecycle-hooks), docs.github.com (cli-hooks-reference y el tutorial), geminicli.com/docs/hooks y su reference.
