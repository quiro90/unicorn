# Hook

El agente llama a `unicorn hook pre-tool|post-tool|session-start --agent claude|codex|qwen|qoder|devin|gemini|copilot|pi` (oculto) con el JSON del evento por stdin. El CLI lo atiende sin clap (`unicorn-cli/src/hook.rs`, `run/wrap.rs`) y el Manager lo escribe en la configuración de cada cliente (`installer/hooks.go`).

## Qué responde (`hook.rs`)

- **`pre-tool`:** si `tool_input.command` de una herramienta de terminal (`Bash`, `PowerShell`, `exec`, `exec_command`, `run_shell_command`, `shell`) es una lectura simple, devuelve `updatedInput` con `unicorn ` delante y el resto igual.
  - Lectura simple (`run/wrap.rs::wraps`): sin `|`, `&`, `;`, `<`, `>`, salto de línea ni comilla abierta fuera de comillas; herramienta de la lista blanca; no `tool::is_direct` ni `curl` que envía o guarda.
  - Cadenas (`run::rewrite`): partes unidas por `&&`, `;` o salto de línea; cada parte es un `cd DIR`/`Set-Location DIR` (se conserva) o una lectura, que recibe su propio `unicorn` delante (`cd x && ls a b; grep -n y f | head` → `cd x && unicorn ls a b; unicorn grep -n y f`). En cada lectura, `2>/dev/null`/`2>&1`/`2>$null` al final y un único `| head [-N]` (bash) o `| Select-Object -First N` (PowerShell) se quitan.
  - Todo o nada: si una parte no es lectura (`cargo build && rg x`) o lleva otro pipe (`tail`, `sort`, `wc`), `>`, `||`, `&` o una parte vacía, la línea no se toca. `unicorn` sale con 0 aunque `rg` no encuentre nada: envolver solo `rg -q x` en `rg -q x && rm y` cambiaría si corre el `rm`.
  - Comprimidos (`run/archives.rs::translate`, en todas las shells): `unzip -l/-v/-Z1`, `zipinfo`, `tar -t…f` y `7z l` se envuelven y Unicorn los responde como `find ARCHIVO`; `unzip -p/-c ARCHIVO m…` y `tar -x…Of ARCHIVO m…`, como `cat ARCHIVO/m`. Extraer o crear (`unzip x.zip`, `tar -xf`, `7z x`, `Expand-Archive`) no se toca.
  - Los nombres dependen de la shell: `ls`, `cat`, `find`, `curl`, `wget`, `tree` solo en bash; `dir`, `type`, `gc` solo en PowerShell; `findstr` en PowerShell y con shell desconocida (Git Bash convierte `/S` en una ruta); `fd`, `git grep` en todas. Con shell desconocida (agentes que no son Claude, en Windows; Codex manda `command` como string sin la shell), solo los que no son alias de otra cosa.
  - En PowerShell, `ls` y `cat` se reescriben con su cmdlet (`unicorn Get-ChildItem …`, `unicorn Get-Content …`); `curl` no se toca (es `Invoke-WebRequest` o `curl.exe` según la versión).
  - Respuesta por agente: Claude y los de su formato **sin decisión** de permiso (las reglas del agente siguen valiendo); Codex con `permissionDecision: "allow"` (lo exige); Pi en el formato de Claude, con sus nombres de herramienta (`bash`, que es bash también en Windows, y `powershell`); Gemini en `hookSpecificOutput.tool_input` (`BeforeTool`).
- **Búsqueda y listado nativos** (`hook.rs::native_search`): se niegan con el comando de Unicorn que los reemplaza. La lectura nativa (`Read`, `read_file`) no se toca, salvo el `Read` de Claude Code sobre un documento o un comprimido (`hook.rs::opaque_read`), que no sabe abrirlos: se niega con `unicorn cat ARCHIVO --words "<key terms>"` o `unicorn ls ARCHIVO`. Lo demás: los agentes la exigen antes de editar.

  | Agente | Herramienta | Reemplazo |
  |---|---|---|
  | Claude Code | `Grep` (`pattern`, `path`, `glob`) | `unicorn rg -n …` |
  | Claude Code | `Glob` | `unicorn rg --files -g …` |
  | Gemini | `grep_search`/`search_file_content` (`pattern`, `dir_path`, `include_pattern`) | `unicorn rg -n …` |
  | Gemini | `glob`, `list_directory` | `unicorn rg --files -g …`, `unicorn ls …` |
  | Qwen | `grep_search` (`pattern`, `path`, `glob`) | `unicorn rg -n …` |
  | Qwen | `glob`, `list_directory` | `unicorn rg --files -g …`, `unicorn ls …` |
  | Pi | `grep` (`pattern`, `path`, `glob`), `find`, `ls` (apagadas por defecto en Pi) | `unicorn rg -n …`, `unicorn rg --files -g …`, `unicorn ls …` |

  - El motivo de la búsqueda de contenido sugiere `--words` sin escribir un valor de ejemplo (la IA copia el `"..."` de un ejemplo).
  - Sin patrón: nada.
  - Qoder y Devin quedan solo con la skill: sus campos no están documentados (paso 00 de [unicorn-captar-herramientas](../archived/2612050527-unicorn-captar-herramientas/00-formatos.md)).
- `Edit`, `Write`, `MultiEdit` y `NotebookEdit` (Claude Code) solo se anotan como eventos de memoria.
- **Web nativa** (`hook.rs::web_replacement`):
  - Búsqueda: Claude Code `WebSearch`, Gemini `google_web_search` y Qwen `web_search` (`query`) se niegan con `unicorn web '<consulta>'`.
  - Lectura: Claude Code `WebFetch` y Qwen `web_fetch` (`url`, `prompt`) se niegan con `unicorn web <URL> '<prompt>'`. Gemini `web_fetch`, con la primera URL y el resto como pregunta.
  - Formato de la negación: Claude y Qwen con `permissionDecision: "deny"`; Gemini con `{"decision": "deny", "reason"}`.
  - Sin consulta o sin URL: nada.
- **`post-tool`** (`hook.rs::shell_run`, `run/after.rs`): el comando de terminal ya corrió tal cual (un script, un bucle, un pipe que `pre-tool` no reescribe). Si Unicorn entiende la salida, la reemplaza por una reordenada o achicada; si no, no imprime nada y la IA recibe la original.
  - Agentes (paso 00 de [salida-post-ejecucion](../archived/2612071513-salida-post-ejecucion/00-agentes.md)):
    - Claude Code (`PostToolUse`, `Bash|PowerShell`): `tool_response.stdout`. Con más de ~30.000 caracteres, Claude Code guarda la salida en su archivo y el hook recibe `stdout` cortado, con `persistedOutputPath` y `persistedOutputSize`: Unicorn lee ese archivo (hasta 32 MB). Responde `updatedToolOutput` con la respuesta original, solo `stdout` cambiado y sin los dos campos de salida guardada.
    - Pi (`tool_result` de `bash`/`powershell`, desde su extensión): `tool_response.stdout` con lo que Pi dejó y `persistedOutputPath` con su archivo de salida completa (`details.fullOutputPath`); responde `updatedToolOutput` como Claude Code y la extensión cambia el texto de `content`.
    - Copilot CLI (`postToolUse`, `bash|powershell`): `toolArgs` es texto JSON y la salida está en `toolResult.textResultForLlm`. Responde `modifiedResult`.
    - Quedan afuera los que no pueden reemplazar la salida: Codex, Qwen y Cursor (solo agregan contexto, que suma tokens), Gemini (el reemplazo le llega a la IA como `Tool result blocked`, un error) y OpenCode (plugin JS con una API que cambió entre v1 y v2).
  - Cuándo interviene (`after::reduce`):
    - El 60 % de las líneas son `archivo:línea:texto` o rutas (se decide con una muestra de 200 líneas), y son al menos 5. Las demás líneas (encabezados del script, otra salida) se entregan tal cual, en su orden, arriba (`-- N lines of other output, as is:`).
    - La mitad de una muestra de 30 rutas existe, desde `cwd` o desde una carpeta que nombra el comando (`Get-ChildItem crates -Recurse -Name`).
  - No interviene si el comando ya usa `unicorn`, ni si la respuesta está interrumpida o falló. Tablas, logs, texto sin rutas y rutas de otra carpeta tampoco se tocan.
  - Qué hace, según el tamaño (`Output::after_budget`):
    - **Hasta `output.after_trigger` × `output.total_tokens`** (1,2 por defecto): solo reordena (`-- N lines reordered by unicorn: most related first, nothing omitted`). Las mismas líneas, sin extractos ni recortes, que la harían perder resultados o pesar más: los archivos por relevancia (coincidencias rankeadas como en `unicorn rg`; rutas por tema, si separa), las líneas de un archivo juntas y en su orden, y al final lo que el agente ya vio ([memoria corta](memoria.md#memoria-corta-memoryrecentrs-agentrs)) y lo de carpetas de dependencias. Si el orden no cambia, la salida queda como está.
    - **Más grande:** la achica con los topes de una respuesta de Unicorn:
      - Oculta las carpetas de dependencias y de compilación (`node_modules/`, `.git/`, `target/`, `__pycache__/`…) y las de `[search] exclude`, con un aviso que dice cuántas.
      - Coincidencias: las rankea como `unicorn rg`, con el patrón del comando, sin strikes ni anexos.
      - Rutas: las ordena por tema si separa, es decir, si las palabras del patrón y del último pedido del usuario coinciden con algunas rutas (no con más del 60 %). El pedido sale de `transcript_path`, leyendo los últimos 256 KB. Si no hay tema, la lista entra tal cual si cabe; si no cabe, se agrupa por carpeta (`carpeta/ (N): a, b, c, …`).
      - Nunca entrega algo más pesado que la original. Si las líneas sin forma ocupan más de la mitad del tope, no interviene.
  - Espacio al achicar: el tope de una respuesta (`output.total_tokens`), del que las líneas sin forma ocupan una parte. Una salida masiva recibe más, con su configuración (`Output::massive_budget`): desde 2 × el tope crece en línea recta hasta `massive_factor` × el tope (2,5 por defecto) en `massive_trigger` × el tope (9 por defecto). Es un techo: se entrega lo que el ranking o la agrupación dejan, no se rellena. Al agrupar, el espacio extra va a más carpetas (30 por cada 1000 tokens) y a 5 ejemplos por carpeta.
  - Repetición: usa la [memoria corta](memoria.md#memoria-corta-memoryrecentrs-agentrs) del agente, por ventana y no por comando. Lo que ese agente ya vio en el proyecto sale de la salida y se pagina el resto (`-- already shown N s ago; showing the N paths not shown then`); si no queda nada sin ver, la salida tal cual desde el principio hasta el techo (`-- all already shown …`). Lo que queda a la vista se anota.
  - Al achicar, la primera línea dice qué se achicó y cómo leer la salida completa: `unicorn cat '<ruta>:1-200'`. La ruta es el archivo del agente si lo guardó él (Claude Code); si no, `<UNICORN_HOME>/after/<n>.txt`, que se borra a las 24 h ([estado.md](estado.md)).
  - `stats` suma cada salida reemplazada con sus tokens antes y después (`Kind::Hook`); una reordenada cuesta una línea.
- **`session-start`:** `additionalContext` = `run::guide()` y, con la memoria de sesiones activada y temas abiertos en el proyecto, la línea `-- session memory: …` ([memoria.md](memoria.md#memoria-de-sesiones)).
- Ante cualquier error o evento desconocido no imprime nada y sale con 0: el agente sigue con su comando. El comando reescrito usa `unicorn` si está en el PATH; si no, la ruta del binario (sin espacios).
- El JSON del evento se parsea una vez (`respond_to`) y sirve para responder y para anotar el evento de memoria.

## Qué escribe el Manager (`hooks.go`, `clients.go`)

- **Por cliente** (los perfiles de Claude Code y Codex, en [instalador.md](instalador.md)): Claude Code (`PreToolUse`, matcher `Bash|PowerShell|Grep|Glob|WebSearch|WebFetch|Edit|Write|MultiEdit|NotebookEdit`, más un grupo `Read` con un handler por extensión de documento o comprimido y `"if": "Read(*.docx)"`…: el hook solo se lanza para esos archivos; y `PostToolUse` con `Bash|PowerShell`), GitHub Copilot (solo `postToolUse`, `bash|powershell`, en un archivo propio `~/.copilot/hooks/unicorn.json` o `$COPILOT_HOME/hooks/unicorn.json`, con `version: 1` y handlers sueltos; desinstalar lo borra), Codex (`PreToolUse` `Bash`), Qwen Code (`~/.qwen/settings.json`, `run_shell_command|grep_search|glob|list_directory|web_search|web_fetch`), Qoder CLI (`~/.qoder/settings.json`, `Bash`), Devin Local (`%APPDATA%\devin\config.json` en Windows, `~/.config/devin/config.json` en los demás; `exec`) y Gemini CLI (`~/.gemini/settings.json`, `BeforeTool`, `run_shell_command|grep_search|search_file_content|glob|list_directory|google_web_search|web_fetch`); todos con `SessionStart`. Formatos: paso 00 de [unicorn-hooks](../archived/2612031030-unicorn-hooks/00-formatos.md), [unicorn-web](../archived/2612031700-unicorn-web/00-formatos.md) y [unicorn-captar-herramientas](../archived/2612050527-unicorn-captar-herramientas/00-formatos.md); el campo `if` de Claude Code, en [unicorn-documentos-mejoras](../archived/2612060459-unicorn-documentos-mejoras/spec.md).
- **Pi** no tiene hooks en JSON: el Manager escribe la extensión `<agent-dir>/extensions/unicorn.ts` (`~/.pi/agent` o `PI_CODING_AGENT_DIR`; plantilla `installer/pi_extension.ts`, en inglés). Arma el evento al estilo Claude Code con los nombres de Pi, llama a `unicorn hook` sin shell (la ruta del binario va tal cual, con espacios) y aplica la respuesta: `tool_call` cambia `input.command` o bloquea `grep`/`find`/`ls`, `tool_result` reemplaza la salida de `bash`/`powershell` sin error, y la guía de `session-start` se pide una vez y se agrega igual al `systemPrompt` en cada `before_agent_start` (no rompe la caché; un mensaje quedaría en cada sesión). Falla abierta: error, JSON inválido o más de 5 s dejan la herramienta igual; Esc corta la llamada. La primera línea es la marca: reinstalar la reemplaza, desmarcar o desinstalar la borra, y un `unicorn.ts` sin la marca no se toca (paso manual). Aviso: reiniciar Pi o `/reload`. Formatos: paso 00 de [hook-pi](../archived/2612081530-hook-pi/00-formatos.md).
- Por evento, un grupo `{"matcher", "hooks": [{"type": "command", "command": "<bin> hook <evento> --agent <cliente>"}]}`. `<bin>` es la ruta del binario con `/`; si tiene espacios, `unicorn` del PATH, y si además no está en el PATH, avisa.
- Reinstalar reemplaza el grupo de unicorn (`isUnicornGroup`, que también reconoce el handler suelto de Copilot), no lo duplica. Avisos: Codex pide aprobarlo con `/hooks`; Qoder necesita reiniciar el IDE; Copilot CLI, reiniciar la CLI.

## Sin verificar

- Prueba a mano en cada cliente instalado, después de reinstalar los hooks: una búsqueda nativa, un `rg … | head` y una búsqueda web pasan por Unicorn.
- `fd` con el programa real; en la PC de desarrollo no está instalado y solo se probó el error.
- Qoder y Devin: falta confirmar los campos de sus herramientas nativas de búsqueda y web. El hook se registra para los comandos de terminal y el inicio de sesión.
- Pi real: la extensión se probó con un Pi simulado en Node 26 y el binario de debug (reescritura, bloqueo de `grep`, achique de 386 KB a 3 KB, binario ausente); falta en un Pi instalado.
- `post-tool` en un Claude Code y un Copilot CLI reales (la forma de la respuesta se probó con eventos armados según la documentación). Latencia medida en build de depuración: ~20–80 ms con salidas chicas o medianas; 5–8 s con 4 MB (44k rutas) o con el ranking de 2.300 coincidencias. Falta medir en release.
