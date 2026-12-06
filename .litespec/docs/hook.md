# Hook

El agente llama a `unicorn hook pre-tool|session-start --agent claude|codex|qwen|qoder|devin|gemini` (oculto) con el JSON del evento por stdin. El CLI lo atiende sin clap (`unicorn-cli/src/hook.rs`, `run/wrap.rs`) y el Manager lo escribe en la configuración de cada cliente (`installer/hooks.go`).

## Qué responde (`hook.rs`)

- **`pre-tool`:** si `tool_input.command` de una herramienta de terminal (`Bash`, `PowerShell`, `exec`, `exec_command`, `run_shell_command`, `shell`) es una lectura simple, devuelve `updatedInput` con `unicorn ` delante y el resto igual.
  - Lectura simple (`run/wrap.rs::wraps`): sin `|`, `&`, `;`, `<`, `>`, salto de línea ni comilla abierta fuera de comillas; herramienta de la lista blanca; no `tool::is_direct` ni `curl` que envía o guarda.
  - Formas compuestas (`run::rewrite`): `cd DIR && CMD` (el `cd` se conserva), `2>/dev/null`/`2>&1`/`2>$null` al final y un único `| head [-N]` (bash) o `| Select-Object -First N` (PowerShell) se aceptan si `CMD` es lectura simple; la redirección y el límite se quitan. Cualquier otro pipe (`tail`, `sort`, `wc`), `>`, `;`, `||` o varios `&&`: no se toca.
  - Comprimidos (`run/archives.rs::translate`, en todas las shells): `unzip -l/-v/-Z1`, `zipinfo`, `tar -t…f` y `7z l` se envuelven y Unicorn los responde como `find ARCHIVO`; `unzip -p/-c ARCHIVO m…` y `tar -x…Of ARCHIVO m…`, como `cat ARCHIVO/m`. Extraer o crear (`unzip x.zip`, `tar -xf`, `7z x`, `Expand-Archive`) no se toca.
  - Los nombres dependen de la shell: `ls`, `cat`, `find`, `curl`, `wget`, `tree` solo en bash; `dir`, `type`, `gc` solo en PowerShell; `findstr` en PowerShell y con shell desconocida (Git Bash convierte `/S` en una ruta); `fd`, `git grep` en todas. Con shell desconocida (agentes que no son Claude, en Windows; Codex manda `command` como string sin la shell), solo los que no son alias de otra cosa.
  - En PowerShell, `ls` y `cat` se reescriben con su cmdlet (`unicorn Get-ChildItem …`, `unicorn Get-Content …`); `curl` no se toca (es `Invoke-WebRequest` o `curl.exe` según la versión).
  - Respuesta por agente: Claude y los de su formato **sin decisión** de permiso (las reglas del agente siguen valiendo); Codex con `permissionDecision: "allow"` (lo exige); Gemini en `hookSpecificOutput.tool_input` (`BeforeTool`).
- **Búsqueda y listado nativos** (`hook.rs::native_search`): se niegan con el comando de Unicorn que los reemplaza. La lectura nativa (`Read`, `read_file`) no se toca, salvo el `Read` de Claude Code sobre un documento o un comprimido (`hook.rs::opaque_read`), que no sabe abrirlos: se niega con `unicorn cat ARCHIVO --words "<key terms>"` o `unicorn ls ARCHIVO`. Lo demás: los agentes la exigen antes de editar.

  | Agente | Herramienta | Reemplazo |
  |---|---|---|
  | Claude Code | `Grep` (`pattern`, `path`, `glob`) | `unicorn rg -n …` |
  | Claude Code | `Glob` | `unicorn rg --files -g …` |
  | Gemini | `grep_search`/`search_file_content` (`pattern`, `dir_path`, `include_pattern`) | `unicorn rg -n …` |
  | Gemini | `glob`, `list_directory` | `unicorn rg --files -g …`, `unicorn ls …` |
  | Qwen | `grep_search` (`pattern`, `path`, `glob`) | `unicorn rg -n …` |
  | Qwen | `glob`, `list_directory` | `unicorn rg --files -g …`, `unicorn ls …` |

  - El motivo de la búsqueda de contenido sugiere `--words` sin escribir un valor de ejemplo (la IA copia el `"..."` de un ejemplo).
  - Sin patrón: nada.
  - Qoder y Devin quedan solo con la skill: sus campos no están documentados (paso 00 de [unicorn-captar-herramientas](../archived/2612050527-unicorn-captar-herramientas/00-formatos.md)).
- `Edit`, `Write`, `MultiEdit` y `NotebookEdit` (Claude Code) solo se anotan como eventos de memoria.
- **Web nativa** (`hook.rs::web_replacement`):
  - Búsqueda: Claude Code `WebSearch`, Gemini `google_web_search` y Qwen `web_search` (`query`) se niegan con `unicorn web '<consulta>'`.
  - Lectura: Claude Code `WebFetch` y Qwen `web_fetch` (`url`, `prompt`) se niegan con `unicorn web <URL> '<prompt>'`. Gemini `web_fetch`, con la primera URL y el resto como pregunta.
  - Formato de la negación: Claude y Qwen con `permissionDecision: "deny"`; Gemini con `{"decision": "deny", "reason"}`.
  - Sin consulta o sin URL: nada.
- **`session-start`:** `additionalContext` = `run::guide()` y, con la memoria de sesiones activada y temas abiertos en el proyecto, la línea `-- session memory: …` ([memoria.md](memoria.md#memoria-de-sesiones)).
- Ante cualquier error o evento desconocido no imprime nada y sale con 0: el agente sigue con su comando. El comando reescrito usa `unicorn` si está en el PATH; si no, la ruta del binario (sin espacios).
- El JSON del evento se parsea una vez (`respond_to`) y sirve para responder y para anotar el evento de memoria.

## Qué escribe el Manager (`hooks.go`, `clients.go`)

- **Por cliente** (los perfiles de Claude Code y Codex, en [instalador.md](instalador.md)): Claude Code (`PreToolUse`, matcher `Bash|PowerShell|Grep|Glob|WebSearch|WebFetch|Edit|Write|MultiEdit|NotebookEdit`, más un grupo `Read` con un handler por extensión de documento o comprimido y `"if": "Read(*.docx)"`…: el hook solo se lanza para esos archivos), Codex (`PreToolUse` `Bash`), Qwen Code (`~/.qwen/settings.json`, `run_shell_command|grep_search|glob|list_directory|web_search|web_fetch`), Qoder CLI (`~/.qoder/settings.json`, `Bash`), Devin Local (`%APPDATA%\devin\config.json` en Windows, `~/.config/devin/config.json` en los demás; `exec`) y Gemini CLI (`~/.gemini/settings.json`, `BeforeTool`, `run_shell_command|grep_search|search_file_content|glob|list_directory|google_web_search|web_fetch`); todos con `SessionStart`. Formatos: paso 00 de [unicorn-hooks](../archived/2612031030-unicorn-hooks/00-formatos.md), [unicorn-web](../archived/2612031700-unicorn-web/00-formatos.md) y [unicorn-captar-herramientas](../archived/2612050527-unicorn-captar-herramientas/00-formatos.md); el campo `if` de Claude Code, en [unicorn-documentos-mejoras](../archived/2612060459-unicorn-documentos-mejoras/spec.md).
- Por evento, un grupo `{"matcher", "hooks": [{"type": "command", "command": "<bin> hook <evento> --agent <cliente>"}]}`. `<bin>` es la ruta del binario con `/`; si tiene espacios, `unicorn` del PATH, y si además no está en el PATH, avisa.
- Reinstalar reemplaza el grupo de unicorn (`isUnicornGroup`), no lo duplica. Avisos: Codex pide aprobarlo con `/hooks`; Qoder necesita reiniciar el IDE.

## Sin verificar

- Prueba a mano en cada cliente instalado, después de reinstalar los hooks: una búsqueda nativa, un `rg … | head` y una búsqueda web pasan por Unicorn.
- `fd` con el programa real; en la PC de desarrollo no está instalado y solo se probó el error.
- Qoder y Devin: campos de sus herramientas de búsqueda y web sin confirmar, por eso quedan solo con la skill.
