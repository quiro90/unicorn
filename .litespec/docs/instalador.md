# Instalador

`installer/` es un módulo Go (`github.com/quiro90/unicorn/installer`, Go 1.25). Usa `charmbracelet/huh` para el asistente y sigue el patrón del instalador de liteSpec.

Todo queda **a nivel usuario** (`unicorn-web`, v0.3.1): sin permisos de administrador, sin instalación de sistema ni por proyecto.

## Compilación

`pwsh -File installer/scripts/build.ps1 [-Version vX.Y.Z] [-TargetDir …]`. El script:

1. compila unicorn release (sin features: Blink y la web siempre van; no hace falta CMake ni libclang);
2. copia `unicorn[.exe]` y `skills/unicorn/SKILL.md` a `installer/payload/`;
3. genera `installer/dist/unicorn-installer[.exe]`.

`payload/` (salvo su `README.md`) y `dist/` no se versionan.

## Flujo

El asistente, o los flags equivalentes, arman un `Plan` (`plan.go`, `wizard.go`) que ejecuta `install()`:

1. **Idioma.**
2. **Detección:** si ya está el binario en `~/.unicorn/bin`, ofrece **modificar** (lo que no se toca queda igual) o **desinstalar todo**.
3. **Clientes:** precargados del registro en una modificación; si no, los que tienen su carpeta en el home (o Claude Code).
4. **Perfiles:** si hay más de una carpeta de Claude Code o de Codex, se eligen en cuáles va (todas marcadas).
5. **API inteligentes** (opcional): casillas en orden Brave Answers, Google Gemini, Perplexity, OpenAI, Grok, con el aviso de que el uso gratuito y la disponibilidad dependen de cada proveedor.
6. **Motores de búsqueda de pago** (opcional): Brave Search y Perplexity Search. El WSM gratuito (DuckDuckGo, Wikipedia, Stack Overflow, Hacker News) no se pregunta: siempre está.
7. Por cada proveedor marcado: la indicación y la URL oficial (`providers.go`) y la clave con entrada oculta. Enter **conserva** la clave guardada o **reutiliza** la de la otra etapa de la misma cuenta (Brave, Perplexity); sin ninguna, confirma omitirlo.
8. **Resumen y confirmación:** clientes con `hook + skill` o `skill`, perfiles, motor (`Blink (code 16M + multilingual 64M, ~318 MB)`) y la web (`WSM (…) · respuesta: … · búsqueda: …`). Nunca muestra claves.

`install()` (`install.go`):

1. layout `~/.unicorn/{bin,models,tmp}`;
2. cierra el daemon de embeddings (`environment.stopEngine`: `<home>/bin/unicorn engine --stop`), porque en Windows un binario en uso no se puede pisar; después, binario y **copia del instalador** en `~/.unicorn/bin/unicorn-installer[.exe]` (`binary.go::copySelf`; no se copia sobre sí misma);
3. `~/.unicorn/unicorn.toml`: solo `[ui] language` (el idioma elegido, para `unicorn stats`), conservando el resto del archivo;
4. PATH de usuario: `HKCU\Environment` en Windows, una línea `# unicorn` en el rc del shell en Unix. `--no-path` lo omite;
5. **los dos modelos Blink siempre** (`models.go`: `blink-code-16m` y `blink-multilingual-64m`);
6. claves (ver abajo);
7. skill en **todos** los clientes y hook en los que lo soportan, por perfil;
8. registro; en una modificación, `pruneDeselected` quita la skill y los hooks registrados que esta vez no se escribieron (clientes o perfiles desmarcados).

**Flags** (`options.go`): `--lang es|en`, `--clients <a,b>`, `--answers <brave-answers,gemini,perplexity,openai,grok>`, `--search <brave,perplexity-search>`, `--no-path`, `--yes`, `--plain`, `--uninstall` y `--version`. Sin `--answers`/`--search` se mantiene lo configurado; `--answers ""` es ninguna. Con `--yes`, la clave de cada proveedor sale de su variable de entorno (`UNICORN_KEY_GEMINI`…) o se conserva la guardada; si no hay ninguna, error de uso que nombra la variable. Con `--yes` van todos los perfiles detectados.

`UNICORN_HOME` sirve solo para tests. En los tests, `environment` inyecta `home`, `userHome`, `getenv`, `payload`, `path`, `models` y `self`, así que no tocan el entorno real ni la red.

## Claves (`keys.go`, `providers.go`)

- Solo en el almacén seguro del usuario (`go-keyring Set("unicorn", id, clave)`), bajo el **id por defecto de cada proveedor** (`UNICORN_KEY_BRAVE_ANSWERS`, `UNICORN_KEY_GEMINI`, `UNICORN_KEY_PERPLEXITY`, `UNICORN_KEY_OPENAI`, `UNICORN_KEY_GROK`, `UNICORN_KEY_BRAVE`, `UNICORN_KEY_PERPLEXITY_SEARCH`). Reutilizar entre etapas copia la clave al id del segundo; así quitar un proveedor borra solo la suya.
- El instalador no escribe `[web.keys]` (unicorn usa los ids por defecto). Archivos, registro, argumentos, logs y resumen contienen como máximo ids.
- Los proveedores que ya no están elegidos pierden su clave del almacén.
- Si el almacén falla: avisa que se use la variable de entorno y no guarda la clave en ningún lado.
- Los tests usan `keyring.MockInit()`, nunca el almacén real.

## Modelos

El catálogo embebido (`installer/models.json`) tiene los dos Blink (`blink-code-16M`, ~64 MB, y `blink-multilingual-64M`, ~268 MB con su tokenizador), con revisión fija de Hugging Face, size y sha256 por archivo. potion ya no se instala; una carpeta vieja en `~/.unicorn/models/` no se toca.

- La descarga va a `<archivo>.part` y se renombra solo si el sha256 coincide.
- Los archivos ya presentes y correctos se reutilizan.

## Skill

`skills/unicorn/SKILL.md` se instala tal cual (`skill.go`) en **todos** los clientes, tengan hook o no: su cuerpo es también la guía que da `unicorn hook session-start` (Rust lo incluye con `include_str!`). Una carpeta compartida por varios clientes (`~/.agents/skills`) se escribe una vez. Los clientes sin carpeta de skills de usuario documentada (Devin Local, ADE, Zed, MiniMax Code) se avisan y se omiten.

## Clientes

Son los 14 de liteSpec (`clients.go`), cada uno con su carpeta de skills de usuario si está documentada.

**Hooks** (`hooks.go`, `hookSpecs`): Claude Code (`<perfil>/settings.json`, matcher `Bash|PowerShell|Grep|Glob|WebSearch|WebFetch`), Codex (`<perfil>/hooks.json`), Qwen Code (`~/.qwen/settings.json`), Qoder CLI (`~/.qoder/settings.json`), Devin Local (`~/.config/devin/config.json` o `%APPDATA%\devin\config.json`) y Gemini CLI (`~/.gemini/settings.json`, evento `BeforeTool`, matcher `run_shell_command|google_web_search|web_fetch`). Formatos y fuentes en el paso 00 de [unicorn-hooks](../archived/2612031030-unicorn-hooks/00-formatos.md) y de [unicorn-web](../specs/2612031700-unicorn-web/00-formatos.md).

- **Entradas:** por evento (antes de la herramienta, con su `matcher`, y `SessionStart`) un grupo `{"matcher", "hooks": [{"type": "command", "command": "<bin> hook <evento> --agent <cliente>"}]}`. `<bin>` es la ruta del binario con `/`; si tiene espacios, `unicorn` del PATH (una ruta entre comillas no vale igual en bash y PowerShell; si falla, el cliente sigue con su comando). Con `--no-path` y espacios, avisa.
- **Reinstalar** reemplaza el grupo de unicorn (`isUnicornGroup`: un comando con `unicorn` y ` hook `), no lo duplica.
- **Avisos:** Codex pide aprobarlo con `/hooks`; Qoder necesita reiniciar el IDE.
- **Fusión mínima** (`json_edit.go`): JSON por posición, sin reformatear lo demás. Antes se crea `.bak-unicorn`.
- **JSONC:** no se toca; se muestra la entrada para agregar a mano.

**Perfiles:**

- Claude Code: `$CLAUDE_CONFIG_DIR` (o `~/.claude`) más todo `~/.claude*` que tenga `.claude.json`. Hooks en `<perfil>/settings.json` y skill en `<perfil>/skills`.
- Codex: `$CODEX_HOME` (o `~/.codex`) más todo `~/.codex*` que tenga `config.toml`. Hooks en `<perfil>/hooks.json`; la skill va a `~/.agents/skills` (compartida).
- Otros con variable documentada: `COPILOT_HOME`, `QWEN_HOME` y `GEMINI_CLI_HOME`.

## Registro y desinstalación

Cada skill, archivo de hooks y clave queda en `~/.unicorn/installations.json` (`client`, `kind`, `file` —el id en las claves— e `installed_at`). Las entradas cuyo archivo ya no tiene unicorn se descartan al leer.

**Detección:** el registro más un escaneo de las skills y los hooks de usuario en **todos** los perfiles y de las claves de todos los proveedores.

**Desinstalar** (desde el asistente, `--uninstall` o la copia en `~/.unicorn/bin`) muestra la lista y pide confirmación, con "no" por defecto. Después quita:

1. las skills `unicorn/`;
2. los grupos de unicorn de cada archivo de hooks (si el arreglo del evento queda vacío, se quita la clave);
3. las claves del almacén;
4. la entrada del PATH;
5. el daemon de embeddings (`unicorn engine --stop`) y `~/.unicorn` (binario, modelos Blink, configuración, índices temporales y la copia del instalador). En Windows, si corre la copia, borra el resto y programa el borrado de la carpeta con un `cmd` desacoplado (`selfremove_windows.go`).

## Sin verificar

- El asistente TUI y la prueba a mano en Windows: instalar, modificar desde la copia (cambiar solo un proveedor), desinstalar.
- El borrado real del PATH en el registro de Windows y el autoborrado de la copia.
- `unicorn.exe` bloqueado por un cliente abierto.
- Instalar encima y desinstalar con el daemon vivo en Windows (los tests usan un `stopEngine` inyectado).
- Linux y macOS en una máquina real.
- Los hooks en cada cliente real (Claude Code y Codex en Windows, como mínimo), y si Codex y Gemini en Windows los corren con PowerShell.

Historia: [unicorn-installer](../archived/2611290050-unicorn-installer/spec.md); alcance por proyecto, `AGENTS.md`, elección de motor y Qwen quitados en [unicorn-web](../specs/2612031700-unicorn-web/spec.md).
