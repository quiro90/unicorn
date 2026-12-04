# Instalador: Unicorn Manager

`installer/` es un módulo Go (`github.com/quiro90/unicorn/installer`, Go 1.26) que compila **`unicorn-manager`**, una aplicación gráfica con **Wails 3** (v3.1.0 fija) y frontend **Svelte 5 + TypeScript** (`installer/frontend/`). No tiene modo terminal ni flags: solo abre la ventana. El diseño de referencia es `installer/design/unicorn-manager-v3.html`.

Todo queda **a nivel usuario**: sin permisos de administrador, sin instalación de sistema ni por proyecto. No toca el código Rust: del CLI usa `unicorn --version`, `unicorn engine --stop` y los archivos que escribe (`stats.json`, `unicorn.toml`).

## Compilación

`pwsh -File installer/scripts/build.ps1 [-Version vX.Y.Z] [-Package] [-TargetDir …]`:

1. compila unicorn release;
2. copia `unicorn[.exe]` y `skills/unicorn/SKILL.md` a `installer/payload/`;
3. `npm ci` y `npm run build` en `installer/frontend/` (el binario embebe `frontend/dist` con `//go:embed`);
4. `go build` → `installer/dist/unicorn-manager[.exe]` (`-H windowsgui` en Windows).

No hace falta el CLI `wails3` para compilar: los bindings TS del servicio están versionados en `frontend/bindings/`. Se regeneran con `wails3 generate bindings -clean -ts -i -d frontend/bindings` (desde `installer/`) cada vez que cambia `ManagerService` o sus tipos. Los recursos de Windows (ícono y manifiesto) son `rsrc_windows_{amd64,arm64}.syso`, generados con `wails3 generate syso` desde `build/windows/` y versionados. En Linux, Wails necesita `libgtk-4-dev` y `libwebkitgtk-6.0-dev` (cgo). `payload/` (salvo su `README.md`), `dist/`, `frontend/dist/` y `frontend/node_modules/` no se versionan.

Para ver la interfaz durante el desarrollo: `wails3 dev` desde `installer/` (o, solo la interfaz, Vite con un servicio simulado; no hay simulación en el repo).

## Flujo

`main.go` crea la ventana sin marco (1180×780, mínimo 900×600) y registra `ManagerService` (`service.go`). El frontend pide `State()` y muestra:

- **Sin instalación** (no existe `~/.unicorn/bin/unicorn[.exe]`): el **asistente** Bienvenida → Agentes → Servicios API → Confirmar → Instalación (`views/Wizard.svelte`). En Confirmar se eligen el PATH (activado) y el acceso directo (desactivado). Al terminar, "Abrir administrador".
- **Con instalación**: el **administrador**, con barra lateral: Resumen, Agentes, Servicios API, Estadísticas, Memorias (relaciones de archivos; sesiones en gris), Modelos y Configuración (idioma, PATH, acceso directo, Mantenimiento con actualizaciones en gris, reaplicar, diagnóstico y desinstalar).

Teclado: Tab y foco visible en todo; Espacio o Enter en interruptores; flechas entre tarjetas de agentes y en la barra lateral; Enter avanza y Alt+←/→ cambia de paso en el asistente; Ctrl+1…7 cambia de sección; Esc cierra diálogos, que atrapan el foco. Tema claro/oscuro en `localStorage`. Textos en español o inglés según `[ui] language` (o el idioma del sistema sin instalación: `lang.go`).

## Servicio (`service.go`)

Una operación a la vez (`TryLock`; la segunda devuelve "hay otra operación en curso"). `Info`/`Warn`/`Progress` llegan a la ventana como eventos `manager:log` y `manager:progress` (`eventUI`, un evento por punto porcentual).

| Método | Qué hace |
|---|---|
| `State()` | Instalado o no, versión, idioma, los 14 clientes (`hook`, `skill`, detectado, elegido), perfiles de Claude Code y Codex, proveedores con `configured` (nunca la clave), PATH, acceso directo, rutas y tamaño de los modelos. Con instalación, los elegidos salen del registro; sin ella, de las carpetas del home (o Claude Code). |
| `Apply(ApplyRequest)` | Arma el `Plan` y llama `install()`. Valida clientes y que cada perfil sea uno detectado. Las claves pasan por `resolveProviders`. |
| `Reapply()` | `Apply` con lo que ya está (clientes y perfiles del registro, proveedores configurados). |
| `Uninstall()` | `uninstall()` (la ventana ya confirmó, con "Cancelar" por defecto). |
| `VerifyModels()` | Descarga y verifica los Blink (`installModels`). |
| `SetPath(bool)`, `SetShortcut(bool)`, `SetLanguage(string)` | Cambios directos de Configuración; el idioma solo se escribe con instalación. |
| `Stats()`, `Diagnostics()` | Ver abajo. |

`AddPath` y `Shortcut` en falso no quitan nada: quitar es `SetPath(false)` y `SetShortcut(false)`.

`install()` (`install.go`):

1. layout `~/.unicorn/{bin,models,tmp}`;
2. cierra el daemon de embeddings (`unicorn engine --stop`, sin ventana de consola: `proc_windows.go`) y copia el binario y la **copia del Manager** en `~/.unicorn/bin/unicorn-manager[.exe]` (`copySelf`; no se copia sobre sí misma);
3. `~/.unicorn/unicorn.toml`: solo `[ui] language`, conservando el resto;
4. PATH de usuario si `AddPath` (`HKCU\Environment` en Windows, una línea `# unicorn` en el rc del shell en Unix);
5. acceso directo si `Shortcut`;
6. **los dos modelos Blink siempre** (`models.go`), avisando cuánto se descarga;
7. claves; 8. skill y hooks por perfil; 9. registro y `pruneDeselected` (quita skill y hooks de lo desmarcado).

## Claves (`keys.go`, `providers.go`)

- Solo en el almacén seguro (`go-keyring Set("unicorn", id, clave)`) bajo el id por defecto de cada proveedor (`UNICORN_KEY_BRAVE_ANSWERS`, `UNICORN_KEY_GEMINI`, `UNICORN_KEY_PERPLEXITY`, `UNICORN_KEY_OPENAI`, `UNICORN_KEY_GROK`, `UNICORN_KEY_BRAVE`, `UNICORN_KEY_PERPLEXITY_SEARCH`).
- La clave se escribe en un campo oculto, queda en memoria del frontend solo hasta que `Apply` termina bien y viaja una vez en `ApplyRequest`; Go la guarda como `sensitive`. `State()` y los eventos nunca la contienen (test `TestApplyKeepsKeysInTheStoreOnly`).
- `resolveProviders`: clave nueva → se guarda; vacía con clave guardada → se conserva; vacía sin guardada → reutiliza la de la otra etapa de la misma cuenta (Brave, Perplexity; se copia bajo su id); sin ninguna → error "X necesita su clave".
- Los proveedores no elegidos pierden su clave. Si el almacén falla, avisa que se use la variable de entorno y no guarda la clave en ningún lado.

## Estadísticas y diagnóstico

- `stats.go` lee `~/.unicorn/stats.json` **sin escribirlo**, formato `v: 1` de `unicorn-core/src/stats.rs` (`Project`). Totales y por proyecto: consultas, búsquedas, tiempo medio (`ms_total/queries`), histograma de 16 rangos (límites copiados de `BUCKETS_MS`), tokens entregados y evitados, % de caché, indexaciones. Sin archivo → `reason: missing`; otra versión o JSON inválido → `reason: format`. No hay datos por día ni por agente: esas tarjetas van en gris.
- `diagnostics.go`: `unicorn --version` (tope de 5 s), si existen binario, Manager, `unicorn.toml`, `stats.json` y acceso directo, PATH, y por modelo si están sus archivos con el tamaño del catálogo (el sha256 lo comprueba `VerifyModels`). El estado del daemon no se informa: no hay un comando que lo diga.

## Acceso directo (`shortcut*.go`)

- Windows: `Unicorn Manager.lnk` en `%APPDATA%\Microsoft\Windows\Start Menu\Programs`, con COM `WScript.Shell` vía `go-ole` (ya viene con Wails), en un hilo fijo propio.
- Linux: `unicorn-manager.desktop` en `$XDG_DATA_HOME/applications` (o `~/.local/share/applications`), con el ícono `~/.unicorn/bin/unicorn-manager.png`.
- macOS: `~/Applications/Unicorn Manager.app` mínimo (Info.plist y un enlace a la copia). Sin verificar en una Mac.
- Queda en el registro (`kind: shortcut`) y la desinstalación lo quita.

## Modelos

El catálogo embebido (`installer/models.json`) tiene `blink-code-16M` (~64 MB) y `blink-multilingual-64M` (~268 MB con su tokenizador), con revisión fija de Hugging Face, size y sha256 por archivo. La descarga va a `<archivo>.part` y se renombra solo si el sha256 coincide; los archivos correctos se reutilizan.

## Skill

`skills/unicorn/SKILL.md` se instala tal cual (`skill.go`) en **todos** los clientes, tengan hook o no: su cuerpo es también la guía que da `unicorn hook session-start`. Una carpeta compartida por varios clientes (`~/.agents/skills`) se escribe una vez. Devin Local, ADE, Zed y MiniMax Code no tienen carpeta de skills de usuario documentada: Devin recibe solo el hook y los otros tres se muestran deshabilitados en la ventana.

## Clientes y hooks

Son los 14 de liteSpec (`clients.go`).

**Hooks** (`hooks.go`, `hookSpecs`): Claude Code (`<perfil>/settings.json`, matcher `Bash|PowerShell|Grep|Glob|WebSearch|WebFetch|Edit|Write|MultiEdit|NotebookEdit`), Codex (`<perfil>/hooks.json`), Qwen Code (`~/.qwen/settings.json`), Qoder CLI (`~/.qoder/settings.json`), Devin Local (`~/.config/devin/config.json` o `%APPDATA%\devin\config.json`) y Gemini CLI (`~/.gemini/settings.json`, evento `BeforeTool`, matcher `run_shell_command|google_web_search|web_fetch`). Formatos y fuentes en el paso 00 de [unicorn-hooks](../archived/2612031030-unicorn-hooks/00-formatos.md) y de [unicorn-web](../archived/2612031700-unicorn-web/00-formatos.md).

- **Entradas:** por evento un grupo `{"matcher", "hooks": [{"type": "command", "command": "<bin> hook <evento> --agent <cliente>"}]}`. `<bin>` es la ruta del binario con `/`; si tiene espacios, `unicorn` del PATH. Si además no está en el PATH, avisa.
- **Reinstalar** reemplaza el grupo de unicorn (`isUnicornGroup`), no lo duplica.
- **Avisos:** Codex pide aprobarlo con `/hooks`; Qoder necesita reiniciar el IDE.
- **Fusión mínima** (`json_edit.go`): JSON por posición, sin reformatear lo demás, con `.bak-unicorn` antes. **JSONC:** no se toca; se muestra la entrada para agregar a mano.

**Perfiles:** Claude Code: `$CLAUDE_CONFIG_DIR` (o `~/.claude`) más todo `~/.claude*` con `.claude.json`. Codex: `$CODEX_HOME` (o `~/.codex`) más todo `~/.codex*` con `config.toml`; su skill va a `~/.agents/skills`. Otros con variable documentada: `COPILOT_HOME`, `QWEN_HOME` y `GEMINI_CLI_HOME`.

## Registro y desinstalación

Cada skill, archivo de hooks, clave y acceso directo queda en `~/.unicorn/installations.json` (`client`, `kind`, `file` —el id en las claves— e `installed_at`). Las entradas cuyo archivo ya no tiene unicorn se descartan al leer.

**Detección:** el registro más un escaneo de skills y hooks de usuario en **todos** los perfiles y de las claves de todos los proveedores.

**Desinstalar** (Configuración, con confirmación) quita skills, grupos de hooks, claves, acceso directo, la entrada del PATH, el daemon y `~/.unicorn`. En Windows, si corre la copia, borra el resto y programa el borrado de la carpeta con un `cmd` desacoplado (`selfremove_windows.go`); la ventana pide cerrarse para terminar.

## Tests

`UNICORN_HOME` sirve solo para tests. `environment` inyecta `home`, `userHome`, `getenv`, `payload`, `path`, `models`, `stopEngine`, `self`, `shortcutDir` y `version`, así que los tests no tocan el entorno real ni la red; el almacén es `keyring.MockInit()`. En Windows, los tests crean un `.lnk` real en una carpeta temporal.

## Sin verificar

- La ventana real en Windows: instalar con teclado, modificar desde la copia (cambiar solo un proveedor, desmarcar un agente), acceso directo y desinstalar con autoborrado. La interfaz se revisó en un navegador con un servicio simulado.
- Linux y macOS en una máquina real (incluido el `.app`).
- `unicorn.exe` bloqueado por un cliente abierto; instalar encima con el daemon vivo en Windows.
- Los hooks en cada cliente real.

Historia: [unicorn-installer](../archived/2611290050-unicorn-installer/spec.md) (TUI); alcance por proyecto y elección de motor quitados en [unicorn-web](../archived/2612031700-unicorn-web/spec.md); Manager gráfico en [unicorn-manager](../archived/2612040233-unicorn-manager/spec.md).

**Memorias** (`memory.go`, `views/Memory.svelte`): subpestañas Relaciones de archivos y Sesiones (en gris). Todo pasa por `unicorn memory status|list|forget|exclude` (JSON, `environment.memory` inyectable en los tests); el Manager no abre la base. **Explorar** lanza `unicorn memory explore` desprendido (`startDetached`: en Windows sin ventana, grupo propio, `BELOW_NORMAL_PRIORITY_CLASS` y fuera del job si se puede; en Unix `setsid` y prioridad 10) y lee el avance cada segundo con `memory status`; cerrar el Manager no corta la exploración y al volver se retoma. **Cancelar** termina el PID. El tope se elige entre 300 y 1024 MB y se escribe en `[memory] relations_mb` de `unicorn.toml`. **Vaciar memoria** (`forget --all`), Excluir/Incluir y Borrar por proyecto, y **Controlar** (búsqueda por ruta, páginas de 25, borrar un archivo con sus relaciones o una relación sola) se bloquean durante una exploración. Detalle en [memoria.md](memoria.md).
