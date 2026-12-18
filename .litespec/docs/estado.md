# Estado: qué archivos deja Unicorn

Todo es a nivel usuario; nada se instala en el sistema ni por proyecto, salvo lo que la persona cree a mano. `UNICORN_HOME` (solo tests) reemplaza las dos raíces:

- **Instalación** (`neural::installation_home`: la carpeta que contiene el `bin/` del binario en uso): `unicorn.toml` de usuario (`config/layer.rs` la prefiere), `models/` y `run/engine.sock`.
- **Usuario** (`index::user_dir`: `~/.unicorn`): `tmp/`, `stats.json`, `memory/` y, con `dev-log`, `logs/`.

Con el binario instalado las dos son `~/.unicorn`; difieren al correr un binario fuera de `bin/` (por ejemplo, desde `target/`).

## `~/.unicorn`

| Ruta | Qué es | Escribe | Lee |
|---|---|---|---|
| `bin/unicorn[.exe]` | el CLI | Manager (`installBinary`) | el agente (hook), el Manager |
| `bin/unicorn-manager[.exe]` | el Manager instalado, el único que se usa (otro ejecutable solo lo actualiza) | Manager (`copySelf`) | accesos directos |
| `bin/unicorn-manager.png` | ícono del `.desktop` (solo Linux) | Manager | escritorio |
| `models/<modelo>/` + `manifest.json` | los dos Blink, con revisión, tamaños y sha256 | Manager (`models.go`) | `neural.rs` |
| `unicorn.toml` | configuración de usuario (`[output]`, `[run]`, `[strikes]`, `[web]`, `[memory]`, `[sessions]`, `[sessions_cloud]`, `[ui]`) | la persona; el Manager `[ui] language`, `[memory]`, `[sessions]` y `[sessions_cloud]` | `config/`, Manager |
| `apis.toml` | modelo y URL elegidos para cada API inteligente y motor de pago (sin claves) | Manager (`apis.go`), la persona | `sources/apis.rs`, Manager (`unicorn apis`) |
| `stats.json`, `stats.lock` | estadísticas por proyecto y por tipo de llamada (`v: 2`), sin texto; el bloqueo de su escritura | CLI y hook (`stats::record`, `record_reduced`) | `unicorn stats`, Manager (solo lectura) |
| `installations.json` | registro del Manager: `completed_at` (instalación terminada o a medias) y la skill, los hooks y los accesos directos que escribió (las claves no: se consultan en el almacén) | Manager | Manager |
| `memory/relations.db`, `events.jsonl` (y sus lotes `events.<pid>-<hora>.jsonl`), `explore.json`, `explore.lock` | memoria de archivos ([memoria.md](memoria.md)) | CLI, hook, daemon, `unicorn memory explore` | CLI (solo lectura), `unicorn memory` |
| `tmp/sources.db` | caché web, salud de cada fuente, pausas de las API (`sessions:<nombre>` para Sesiones Cloud) y registro de últimas búsquedas web (`web_log`, hasta `[web] log_limit`, sin respuestas ni claves); nunca conversaciones | CLI | CLI (Manager vía `unicorn apis --log`) |
| `tmp/semantic.db` | caché de vectores cuando el proyecto no tiene índice | CLI | CLI |
| `tmp/strikes.json` | strikes por proyecto | CLI | CLI |
| `memory/sessions.db`, `sessions-events.jsonl` (y sus lotes `sessions-events.<pid>-<hora>.jsonl`), `sessions.lock` | memoria de sesiones (`user_version` 3; las lecturas son de solo lectura y, al descartar otra versión en una escritura o corrida, también se vacían `sessions-events.jsonl` y sus lotes; [memoria.md](memoria.md#memoria-de-sesiones)) | `unicorn memory sessions`, escrituras de `unicorn memory sessions-*`, `recall` (eventos) | `recall`, hook, `unicorn memory` (solo lectura en consultas) |
| `logs/dev.jsonl`, `logs/dev.old<N>.jsonl` | registro de diagnóstico, una línea JSON por evento (`devlog/`); al pasar 5 MB, `dev.jsonl` pasa al primer `dev.old<N>.jsonl` libre. **Solo existe con una compilación `--features dev-log`** ([benchmarks.md](benchmarks.md#features-de-compilación-para-medir)); nunca se borra solo. Guarda comandos y entradas completas | todo proceso `unicorn` | la persona (y la borra a mano) |
| `memory/sessions-setup.json`, `memory/calibrate/` | intervalo y última calibración; registros de cada prueba de `llama-server` | Manager, `sessions-calibrate` | Manager, la persona |
| `llama/<vulkan\|cpu\|metal>/`, `models/gemma-4-e4b/`, `models/gemma-4-12b/` | `llama-server` y los modelos descargados de la memoria de sesiones | Manager | `unicorn memory sessions` |
| `tmp/recent.json` | memoria corta: rutas mostradas o sugeridas a cada agente por proyecto, e ids de los puntos que le dio `recall`, durante `[memory] recent_secs` (sin texto) | CLI, hook | CLI, hook |
| `after/<n>.txt` | salida completa de un comando que el hook `post-tool` achicó, si el agente no la guardó en su propio archivo ([hook.md](hook.md)); se borran a las 24 h, al escribir una nueva. Puede tener lo mismo que el historial del agente | hook | la IA con `unicorn cat` |
| `tmp/memory-eval/` | bases de prueba de `admin memory-eval` | CLI | CLI |
| `tmp/sessions-eval/<label>/` | `report.md`, `notes.md`, `grading.csv`, `blocks.jsonl`, `sessions.db` y `llama-server.log` de `admin sessions-eval` | CLI | la persona |
| `run/engine.sock` | canal del daemon (Unix; en Windows es un named pipe) | `unicorn engine` | CLI |

Sin `~/.unicorn`, lo de `tmp/` va a la temporal del sistema (`<tmp>/unicorn`).

Al desinstalar se pueden conservar cuatro grupos, que quedan tal cual y una reinstalación usa si los acepta (`dataGroup`, [instalador.md](instalador.md#registro-y-desinstalación-registrygo-uninstallgo)): **Memoria** (`memory/` salvo lo de Configuración y `llama-server.log`), **Configuración** (`unicorn.toml`, `apis.toml`, `memory/sessions-setup.json`, `memory/calibrate/`), **Modelos** (`models/` y `llama/`) y **Métricas** (`stats.json`, `stats.lock`). Lo demás (`bin/`, `installations.json`, `tmp/`, `logs/`, `after/`, `run/`) se borra siempre.

## En el proyecto

- `.unicorn/index.db`: índice opcional (`unicorn admin index`; `UNICORN_INDEX_DIR` lo mueve). Guarda los documentos como su Markdown y una fila por entrada de cada comprimido (`backup.zip/src/a.rs`, con la fecha del comprimido: se releen solo si cambia); si cambia el esquema (`SCHEMA_VERSION`), se rearma. Junto a él, `semantic.db` y un `.gitignore` con `*` (`index::write_gitignore`), para que git no vea la carpeta.
- `.unicorn/unicorn.toml`: configuración del proyecto (la más cercana hacia arriba), campo a campo sobre la de usuario.
- La raíz del proyecto para estadísticas, strikes y memoria es la primera carpeta hacia arriba con `.unicorn/index.db` o `.git` (`stats::project_root`).

## En cada cliente

- MiniMax Code usa `<perfil>/hooks.json` y Antigravity usa `~/.gemini/config/hooks.json`. Desmarcar y desinstalar retiran los comandos de Unicorn y el grupo vacío de Antigravity. Si en MiniMax solo quedan `enabled: true` y `hooks: {}`, se elimina el archivo.

- Skill: `<carpeta de skills>/unicorn/SKILL.md` (una vez por carpeta, aunque la compartan varios clientes).
- Hooks: un grupo de unicorn por evento dentro del JSON del cliente, sin respaldo (si al quitarlos queda solo un `hooks` vacío, el archivo se borra); Copilot CLI, en cambio, tiene su propio `hooks/unicorn.json`, y Pi, la extensión `<agent-dir>/extensions/unicorn.ts` (`~/.pi/agent` o `PI_CODING_AGENT_DIR`), que el Manager escribe entera y borra al desmarcar Pi o desinstalar. Hermes Agent: entradas de unicorn bajo `hooks:` en `<perfil>/config.yaml` (lo demás del archivo queda; el archivo nunca se borra). OpenClaw: la carpeta `<perfil>/extensions/unicorn/` (`index.ts` y `openclaw.plugin.json`), escrita entera; al desmarcar el perfil o desinstalar se borran esos dos archivos y la carpeta si quedó vacía, más `plugins.entries.unicorn` en su `openclaw.json`, que cambia su propia CLI (`plugins enable`/`disable`). Rutas por cliente en [instalador.md](instalador.md).
- Historiales: solo lectura, nunca se escriben. La memoria de archivos lee Claude Code y Codex; la de sesiones, además, Qoder, Qwen Code, Copilot CLI, MiniMax Code (también su `runtime-state.sqlite`), Gemini CLI, Cursor, Antigravity, OpenCode, Pi, Cline, Hermes Agent, OpenClaw, Copilot Chat de VS Code, DAEX (también los metadatos del chat y `ade.db`) y Zed. Las bases SQLite se abren en modo solo lectura. Rutas en [memoria.md](memoria.md#agentes).

## Fuera de archivos

- Claves de API: almacén seguro del sistema, servicio `unicorn`, cuenta = id (`UNICORN_KEY_*`; las de Sesiones Cloud, `UNICORN_KEY_SESSIONS_*`). Una variable de entorno con el mismo id la reemplaza.
- PATH de usuario: `HKCU\Environment\Path` en Windows; una línea marcada `# unicorn` en el rc del shell en Unix.
- Accesos directos, los que se eligieron en el asistente (menú del sistema, Escritorio o los dos; la elección queda en `installations.json`): `Unicorn Manager.lnk` (Menú Inicio y Escritorio), `unicorn-manager.desktop` (XDG `applications` y `XDG_DESKTOP_DIR`) o `Unicorn Manager.app` (`~/Applications` y `~/Desktop`).

Desinstalar quita siempre el PATH, los accesos directos y, en cada cliente, la skill y los hooks; las claves quedan solo si se marcan para conservar (ver [instalador.md](instalador.md)).

## Descargas del Manager

Cada descarga de una actualización crea una carpeta exclusiva `unicorn-<tag>-<identificador>` dentro de Descargas del usuario (carpeta conocida de Windows, `~/Downloads` en macOS y `XDG_DOWNLOAD_DIR` en Linux con `~/Downloads` por defecto). Contiene el paquete verificado y `unicorn-manager[.exe]` extraído. Ambos quedan disponibles después de abrir el instalador. Si la preparación falla, se elimina la carpeta de ese intento. Una copia alterada o borrada después de la descarga requiere descargar de nuevo.
