# Instalador: Unicorn Manager

`installer/` es un módulo Go (`github.com/quiro90/unicorn/installer`) que compila **`unicorn-manager`**: una aplicación gráfica con **Wails 3** (v3.1.0) y frontend **Svelte 5 + TypeScript** (`installer/frontend/`). No tiene modo terminal ni flags. Todo queda **a nivel usuario**, sin permisos de administrador. No abre bases ni código de Unicorn: usa el binario (`unicorn --version`, `unicorn engine --stop`, `unicorn memory …`) y sus archivos (`stats.json`, `unicorn.toml`). Qué deja en el equipo: [estado.md](estado.md).

## Flujo

1. `main.go` abre la ventana sin marco y registra `ManagerService`. La ventana pide `State()`:
   - sin `~/.unicorn/bin/unicorn[.exe]`: el **asistente** (Bienvenida → Agentes → Servicios API → Confirmar → Instalación; `views/Wizard.svelte`);
   - con instalación: el **administrador** (Resumen, Agentes, Servicios API, Estadísticas, Memorias, Modelos, Configuración).
2. **Instalar o modificar:** `Apply(ApplyRequest)` → `newPlan` valida clientes, perfiles (solo detectados) y proveedores → `install()` (`install.go`), en orden:
   1. carpetas `~/.unicorn/{bin,models,tmp}`;
   2. `unicorn engine --stop` (en Windows un binario en uso no se puede pisar), copia del binario y de la **copia del Manager** (`bin/unicorn-manager[.exe]`; no se copia sobre sí misma);
   3. `[ui] language` en `unicorn.toml`, conservando el resto;
   4. PATH de usuario si `AddPath`; acceso directo si `Shortcut`;
   5. **los dos modelos Blink siempre**, avisando cuánto se descarga;
   6. claves; skill en cada cliente; hooks en los que lo soportan (cada uno queda en `installations.json` al escribirse);
   7. `pruneDeselected`: quita skill y hooks registrados que no se volvieron a escribir (lo desmarcado).
3. **Usar:** el agente llama al hook ([hook.md](hook.md)) y corre `unicorn <comando>` ([cli.md](cli.md)).
4. **Desinstalar** (Configuración, con confirmación): ver abajo.

## Reglas y excepciones

### Servicio (`service.go`)

- Una operación a la vez (`run` con `TryLock`; la segunda devuelve "hay otra operación en curso"). `Info`/`Warn`/`Progress` llegan como eventos `manager:log` y `manager:progress` (`eventui.go`, un evento por punto porcentual).
- Los errores salen en el idioma de la operación (`lang.text`), salvo los internos de `readTOML` y el detalle de `json_edit.go`.
- `AddPath` y `Shortcut` en falso no quitan nada: quitar es `SetPath(false)` y `SetShortcut(false)`.
- Los métodos `Memory*`, `SetLanguage`, `SetMemoryBudget` y los `Sessions*` cortos no pasan por `run`; `SessionsEnable` y `SessionsRecalibrate` sí (descargan y calibran, con registro).

| Método | Qué hace |
|---|---|
| `State()` | `currentState` (`state.go`): instalado o no, versión, idioma, los 14 clientes (`hook`, `skill`, detectado, elegido), perfiles de Claude Code y Codex, proveedores con `configured` (nunca la clave), PATH, acceso directo, rutas y tamaño de los modelos. Con instalación, lo elegido sale del registro; sin ella, de las carpetas del home (o Claude Code). |
| `Apply`, `Reapply()` | Instalar o modificar; `Reapply` repite lo que ya está (clientes y perfiles del registro, proveedores configurados). |
| `Uninstall()` | `uninstall()` (la ventana ya confirmó, con "Cancelar" por defecto). |
| `VerifyModels()` | Comprueba el sha256 y descarga lo que falte. |
| `SetPath`, `SetShortcut`, `SetLanguage` | Cambios directos de Configuración; el idioma solo se escribe con instalación. |
| `Stats()`, `Diagnostics()` | Lectura de `stats.json` y estado de la instalación. |
| `Memory*`, `SetMemoryBudget` | Pestaña Memorias, relaciones de archivos (abajo). |
| `Sessions*` | Pestaña Memorias, sesiones (abajo). |

### Clientes, skill y hooks (`clients.go`, `skill.go`, `hooks.go`)

- **Tabla única:** cada fila de `clients` tiene la carpeta de skills, la variable que mueve su configuración (`COPILOT_HOME`, `GEMINI_CLI_HOME`, `QWEN_HOME`), sus perfiles, su hook (`hookSpec`) y el aviso para la persona. Agregar un cliente es agregar una fila; `TestClientTargets` fija los destinos de los 14.
- **Skill:** `skills/unicorn/SKILL.md` tal cual, en **todos** los clientes con carpeta de skills (también los que tienen hook): su cuerpo es la guía de `session-start`. Una carpeta compartida (`~/.agents/skills`) se escribe una vez. Devin Local, ADE, Zed y MiniMax Code no tienen carpeta documentada: Devin recibe solo el hook y los otros se muestran deshabilitados.
- **Perfiles:** Claude Code: `$CLAUDE_CONFIG_DIR` (o `~/.claude`) más todo `~/.claude*` con `.claude.json` (el de `~/.claude` es `~/.claude.json`); hooks en `<perfil>/settings.json` y skill en `<perfil>/skills`. Codex: `$CODEX_HOME` (o `~/.codex`) más todo `~/.codex*` con `config.toml`; hooks en `<perfil>/hooks.json`, skill en `~/.agents/skills`.
- **Hooks:** qué evento y matcher escribe en cada cliente, y el formato del grupo: [hook.md](hook.md).
- **Fusión mínima** (`json_edit.go`): edita por posición sin reformatear lo demás, con `.bak-unicorn` antes. JSONC o estructura inesperada: no se toca y se muestra la entrada para agregar a mano.

### Claves (`keys.go`, `providers.go`)

- Solo en el almacén seguro (`go-keyring`, servicio `unicorn`) bajo el id por defecto de cada proveedor (`UNICORN_KEY_BRAVE_ANSWERS`, `_GEMINI`, `_PERPLEXITY`, `_OPENAI`, `_GROK`, `_BRAVE`, `_PERPLEXITY_SEARCH`). El registro guarda solo el id.
- La clave viaja una vez en `ApplyRequest` y en Go es `sensitive`; `State()` y los eventos nunca la tienen (`TestApplyKeepsKeysInTheStoreOnly`).
- `resolveProviders`: clave nueva → se guarda; vacía con guardada → se conserva; vacía sin guardada → se copia la de la otra etapa de la misma cuenta (Brave, Perplexity); sin ninguna → error "X necesita su clave".
- Los proveedores no elegidos pierden su clave. Si el almacén falla, avisa que se use la variable de entorno y no guarda la clave en otro lado.

### Registro y desinstalación (`registry.go`, `uninstall.go`)

- `installations.json`: `client`, `kind` (`skill`, `hook`, `key`, `shortcut`), `file` (el id en las claves) e `installed_at`. Al leer se descarta lo que ya no tiene unicorn.
- **Detección:** el registro más un escaneo de skills y hooks en **todos** los perfiles y de las claves de todos los proveedores.
- **Desinstalar** quita skills, grupos de hooks, claves, acceso directo, la entrada del PATH, la tarea programada de la memoria de sesiones, el daemon y `~/.unicorn` (con `llama/`, el modelo y `sessions.db`; un `llama-server` que ya estaba en el equipo no se toca); si algo falla sigue con lo demás y lo informa. En Windows, si corre la copia, programa el borrado de la carpeta con un `cmd` desacoplado (`selfremove_windows.go`) y la ventana pide cerrarse.

### Memorias (`memory.go`, `views/Memory.svelte`)

- Subpestañas Relaciones de archivos y Sesiones. Todo pasa por `unicorn memory …` (JSON).
- **Explorar** lanza `unicorn memory explore` desprendido (`startDetached`: en Windows sin ventana, grupo propio, prioridad baja y fuera del job si se puede; en Unix `setsid` y prioridad 10) y lee el avance cada segundo; cerrar el Manager no la corta. **Cancelar** termina el PID.
- Tope entre 300 y 1024 MB en `[memory] relations_mb`. Vaciar, Excluir/Incluir, Borrar por proyecto y **Controlar** (por ruta, páginas de 25, borrar un archivo o una relación) se bloquean durante una exploración. Detalle en [memoria.md](memoria.md).

### Memoria de sesiones (`sessions.go`, `llama.go`, `schedule.go`, `views/Sessions.svelte`)

- **Activar** (`SessionsPlan`, `SessionsEnable`): `findServers` busca `llama-server` en `<home>/llama/*/`, el PATH, los enlaces de winget y Homebrew, y lee su build con `--version` (más viejo que el catálogo: se marca). Si no se elige uno, se baja la build del catálogo embebido `llama.json` (releases de `ggml-org/llama.cpp`, versión fija, tamaño y sha256): Vulkan si existe el cargador del sistema (`vulkan-1.dll`, `libvulkan.so.1`), si no CPU; en macOS con Apple Silicon, Metal. Se extrae a `<home>/llama/<vulkan|cpu|metal>/` sin la carpeta raíz del paquete, rechazando rutas fuera de la carpeta. El modelo (Gemma 4 E4B Q5_K_M, revisión fija de Hugging Face) va a `<home>/models/gemma-4-e4b/` con el mismo `fetchVerified` que los Blink. La ventana muestra los tamaños y pide confirmación antes.
- **Calibrar:** `unicorn memory sessions-calibrate --server --model` (`calibrate.rs`, hasta una hora): prueba `-ngl 99 -ub 256|128|64 -fa off` y CPU con una entrada del tamaño de un bloque y elige la más rápida que termina. Los flags elegidos van a `[sessions] args`; la calibración y el intervalo, a `memory/sessions-setup.json` (para «Volver a lo calibrado»).
- **`[sessions]`** en `unicorn.toml`: `enabled`, `server`, `model` (rutas absolutas), `args`, `budget_mb` (300–3072). **Avanzado** edita el `llama-server` y los flags (texto separado por espacios), vuelve a lo calibrado o calibra de nuevo.
- **Tarea programada** cada 5, 15 (por defecto), 30 o 60 min: Windows `schtasks` que corre `unicorn-manager.exe --sessions` (aplicación de ventana: lanza `unicorn memory sessions` sin consola y termina); Linux `unicorn-sessions.service` y `.timer` de systemd de usuario; macOS `dev.unicorn.sessions.plist` en `~/Library/LaunchAgents` (`RunAtLoad`). Desactivar la quita; lo guardado queda.
- **Desactivación sola:** si `SessionsStatus` ve `enabled` con `missing` (falta el servidor o el modelo), escribe `enabled = false`, quita la tarea y avisa; los datos quedan y activar de nuevo vuelve a descargar.
- **Explorar:** proyectos → temas (búsqueda por título o tag, páginas de 25) → tema con sus notas (fecha, agente, sesión, líneas reemplazadas tachadas, fragmentos sin respaldo); borrar nota, tema, proyecto o todo; excluir; procesar ahora y cancelar.

### Estadísticas, diagnóstico y modelos

- `stats.go` lee `stats.json` **sin escribirlo** (`v: 1`): totales y por proyecto (consultas, búsquedas, tiempo medio, histograma de 16 rangos, tokens entregados y evitados, % de caché, indexaciones). Sin archivo → `reason: missing`; otra versión o JSON inválido → `reason: format`. No hay datos por día ni por agente.
- `diagnostics.go`: `unicorn --version` (tope de 5 s), si existen binario, Manager, `unicorn.toml`, `stats.json` y acceso directo, PATH, y por modelo si están sus archivos con el tamaño del catálogo (el sha256 lo comprueba `VerifyModels`). El estado del daemon no se informa.
- Catálogo embebido `models.json`: `blink-code-16M` (~63 MB) y `blink-multilingual-64M` (~255 MB; MB de 1.048.576 bytes, como en la pantalla), revisión fija de Hugging Face, tamaño y sha256 por archivo. Se descarga a `<archivo>.part` y se renombra solo si el sha256 coincide; lo correcto se reutiliza.

### PATH y acceso directo (`path*.go`, `shortcut*.go`)

- PATH: `HKCU\Environment\Path` en Windows (conserva `REG_EXPAND_SZ` y avisa a las ventanas abiertas); una línea con `# unicorn` en el rc del shell en Unix (zsh, bash, fish o `.profile`).
- Acceso directo: Windows `Unicorn Manager.lnk` en el Menú Inicio (COM `WScript.Shell` vía `go-ole`, en un hilo propio); Linux `unicorn-manager.desktop` en `$XDG_DATA_HOME/applications`; macOS un `.app` mínimo en `~/Applications`. Queda en el registro.

## Compilación

`pwsh -File installer/scripts/build.ps1 [-Version vX.Y.Z] [-Package] [-TargetDir …]`: compila unicorn release, copia `unicorn[.exe]` y `skills/unicorn/SKILL.md` a `installer/payload/`, corre `npm ci` y `npm run build` en `frontend/` (el binario embebe `frontend/dist`) y `go build` → `installer/dist/unicorn-manager[.exe]` (`-H windowsgui` en Windows).

- No hace falta `wails3` para compilar: los bindings TS están versionados en `frontend/bindings/`. Se regeneran con `wails3 generate bindings -clean -ts -i -d frontend/bindings` (desde `installer/`) cuando cambia `ManagerService` o sus tipos.
- Recursos de Windows: `rsrc_windows_{amd64,arm64}.syso` (`wails3 generate syso`), versionados. En Linux, cgo con `libgtk-4-dev` y `libwebkitgtk-6.0-dev`.
- No se versionan `payload/` (salvo su `README.md`), `dist/`, `frontend/dist/` ni `frontend/node_modules/`. Para la interfaz: `wails3 dev`.

## Dónde está el código

| Archivo | Qué |
|---|---|
| `service.go`, `state.go`, `eventui.go` | lo que llama la ventana, la foto de `State` y los eventos |
| `plan.go`, `install.go`, `uninstall.go` | validación del pedido, instalación y desinstalación |
| `clients.go`, `providers.go`, `models.go` (`models.json`) | catálogos: clientes, API y modelos |
| `binary.go`, `skill.go`, `hooks.go`, `json_edit.go`, `keys.go`, `unicorn_toml.go`, `registry.go` | lo que se escribe en el equipo |
| `memory.go`, `sessions.go`, `stats.go`, `diagnostics.go` | pestañas que leen de Unicorn |
| `llama.go` (`llama.json`), `schedule.go` | `llama-server` y modelo de la memoria de sesiones, tarea programada |
| `environment.go`, `fsutil.go`, `path*.go`, `shortcut*.go`, `proc_*.go`, `selfremove_*.go`, `locale_*.go`, `lang.go` | entorno inyectable y diferencias por sistema |

**Tests:** `environment` inyecta `home`, `userHome`, `getenv`, `payload`, `path`, `models`, `stopEngine`, `self`, `shortcutDir`, `version`, `memory` (con `long` para la calibración), `llama` (sistema, catálogo y hosts de descarga) y `schedule` (los comandos del sistema se anotan), así que no tocan el entorno real ni la red; el almacén es `keyring.MockInit()`. En Windows crean un `.lnk` real en una carpeta temporal. `UNICORN_HOME` es solo para tests.

## Sin verificar

- La ventana real en Windows: instalar con teclado, modificar desde la copia, acceso directo y desinstalar con autoborrado (la interfaz se revisó en un navegador con un servicio simulado).
- Linux y macOS en una máquina real (incluido el `.app`).
- `unicorn.exe` bloqueado por un cliente abierto; instalar encima con el daemon vivo en Windows.
- Los hooks en cada cliente real.
- La memoria de sesiones de punta a punta desde la ventana (descarga real, calibración y tarea programada), y la tarea en Linux y macOS.
- La opción CUDA y MLX (`mlx-lm`) en macOS no están: Vulkan cubre NVIDIA, AMD e Intel; macOS usa Metal.
