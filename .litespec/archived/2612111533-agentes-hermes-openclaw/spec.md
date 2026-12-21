# Agentes · Hermes Agent y OpenClaw (skill, hook y perfiles)

**Estado:** done. Archivo autorizado el 2026-12-11 («ok archiva el spec»); la prueba en Hermes y OpenClaw reales queda en los pendientes de [index.md](../../docs/index.md#pendientes-abiertos). **Explore:** hecho con la documentación pública y el código fuente (ver «Fuentes» y el paso 00); nada instalado ni probado. **Implementación:** autorizada el 2026-12-11 («aplica los cambios»), con D1–D4 como se proponen. El mismo día la persona aprobó:
- bajar `go.yaml.in/yaml/v3`;
- que el permiso de conversación de OpenClaw lo dé la persona;
- no reescribir donde la terminal es remota.

**Cambios del paso 00:** Hermes y OpenClaw quedan **sin post-tool**, y la guía de OpenClaw necesita un permiso que da la persona. **Archivo:** solo con pedido explícito.

## Pedido

La persona pidió el 2026-12-11 sumar **Hermes Agent** (Nous Research) y **OpenClaw** a los agentes del Manager, con skill, hook y perfiles detectados como ya hace con Claude Code y Codex. La instalación tiene que ser automática: elegir o desmarcar el agente o un perfil en la ventana instala o quita todo. Odysseus queda **descartado**: no tiene hooks sobre herramientas, su plugin es solo una propuesta y su shell corre dentro de Docker (análisis del 2026-12-11).

## Objetivo

| | Hermes Agent | OpenClaw |
|---|---|---|
| Skill | `<perfil>/skills/unicorn/SKILL.md` | `<perfil>/skills/unicorn/SKILL.md` |
| Antes de la herramienta | Hook de shell `pre_tool_call` en `<perfil>/config.yaml` | Plugin propio con `before_tool_call` en `<perfil>/extensions/unicorn/` |
| Después (achicar la salida) | `transform_terminal_output` o `transform_tool_result` (paso 00 elige) | Solo si el paso 00 encuentra un punto que cambie lo que ve el modelo (D4) |
| Guía al empezar | `pre_llm_call` solo en el primer turno (`is_first_turn`) | `before_prompt_build` → `appendSystemContext` |
| Perfiles | `~/.hermes` (o `HERMES_HOME`) y `~/.hermes/profiles/<nombre>/` con `config.yaml` | `~/.openclaw` (o `OPENCLAW_STATE_DIR`) y `~/.openclaw-<nombre>/` con `openclaw.json` |
| Aviso en la ventana | Aprobar el hook la primera vez (D1) | Reiniciar el gateway (`openclaw gateway restart`) |

Los dos leen `AGENTS.md` solos. Unicorn no escribe `AGENTS.md`, así que no hay nada que hacer ahí.

## Fuera de alcance

- **Memoria de sesiones** de Hermes y OpenClaw: leer sus transcripciones (`state.db`/`sessions/` de Hermes, sesiones del gateway de OpenClaw) para `memory/sessions/agents.rs`. Va en un spec aparte, después de este.
- Backends remotos de terminal: Hermes `docker`, `ssh`, `modal` o `daytona`, y OpenClaw `exec` con `host: sandbox`, `node` o en un worker. Ahí no está `unicorn`, así que el hook **no reescribe** (ver el paso 00, punto 5).
- Gateways de mensajería (Telegram, Discord, Slack): el hook corre igual si el gateway usa el perfil, pero no se prueba ni se documenta como caso aparte.
- Odysseus.

## Decisiones abiertas (las decide la persona)

| # | Pregunta | Propuesta |
|---|---|---|
| D1 | **Consentimiento de Hermes.** Hermes pide aprobar cada par `(evento, comando)` la primera vez y lo guarda en `<perfil>/shell-hooks-allowlist.json`. ¿Esa aprobación la da la persona o la escribe el Manager? | **La persona.** Se muestra el aviso «Hermes: aprueba el hook la primera vez que abras `hermes chat`», como el de Codex. El Manager **no** toca el allowlist ni `hooks_auto_accept`: sería saltear un control de seguridad del agente (AGENTS.md, Seguridad y autorización). Limitación conocida: en el gateway, cron o ACP el hook queda inactivo hasta aprobarlo en un `hermes chat`. |
| D2 | **Dependencia nueva para YAML.** Editar `config.yaml` sin romper lo de la persona pide un parser con nodos. | `go.yaml.in/yaml/v3`: la continuación mantenida de `gopkg.in/yaml.v3`, que está archivada. Se usa su API de nodos para conservar orden y comentarios. Bajarla se pregunta antes (nombre, origen y tamaño, AGENTS.md). |
| D3 | **Activar el plugin de OpenClaw.** `openclaw.json` es **JSON5**, y nuestro editor de JSON (`editConfigFile`) no lo lee. | Por orden: (a) si el paso 00 confirma que un plugin en `<perfil>/extensions/` se carga solo, no se toca `openclaw.json`. (b) Si hace falta activarlo, se corre `openclaw [--profile <n>] plugins enable unicorn` y la CLI de OpenClaw edita su propio JSON5. (c) Si `openclaw` no está en el PATH, un `NextStep` con ese comando. **No** se agrega un parser JSON5 propio. |
| D4 | **Achicar la salida en OpenClaw.** El issue openclaw/openclaw#164355 dice que ningún hook cambia el resultado que ve el modelo en la misma corrida: `tool_result_persist` solo reescribe la transcripción. | Si el paso 00 lo confirma, OpenClaw queda **sin post-tool**, como Codex, y la limitación se documenta. No se inventa un rodeo. |

## Reglas de AGENTS.md que gobiernan este cambio

Son obligatorias en cada paso, y la revisión de cada paso las comprueba.

**Arquitectura**
- **El núcleo no cambia por el CLI.** Todo va en `crates/unicorn-cli/src/hook/` y en `installer/`. En `unicorn-core` solo se toca, si el paso 00 lo justifica, la lista `SESSION_VARS` de `agent.rs` (un dato, sin lógica nueva).
- **El script es fino y el CLI decide**, como la extensión de Pi. El plugin de OpenClaw no reescribe nada: arma el evento, llama a `unicorn hook <evento> --agent openclaw` por stdin y aplica la respuesta. Hermes llama al binario directamente. La reescritura, la negación de búsquedas nativas, el achique y sus tests quedan en Rust.
- **Un solo lugar por formato:** `hook/agent.rs` conoce el JSON de cada agente; `hook/tools.rs`, sus herramientas de búsqueda. `clients.go` sigue siendo «todo lo que el Manager sabe de un cliente está en su fila».
- **Sin duplicar ni abstraer de más:**
  - La extensión de Pi y el plugin de OpenClaw se escriben con el **mismo** mecanismo de «archivo propio con marca». `pi.go` se generaliza en lugar de copiarse a `openclaw.go`.
  - Los perfiles usan `profilesUnder`, y una sola variante para perfiles anidados (Hermes).
  - No se agregan interfaces, capas ni configuración nuevas. Un agente nuevo es una variante del enum y una fila.
- **Dependencias inyectadas:** las rutas salen de `environment` (`userHome`, `getenv`); la ejecución de `openclaw` (D3-b) pasa por una función inyectable para los tests.

**Legibilidad y limpieza**
- Nombres descriptivos, funciones cortas de un solo propósito, el flujo principal arriba y los detalles abajo.
- Comentarios **en español** que explican el porqué.
- Todo texto que lee el agente, en **inglés**: guía de `session-start`, motivos de negación, mensajes del plugin y del hook.
- Se borran el código muerto y los comentarios que queden viejos en el mismo cambio. Por ejemplo: el comentario «Codex, Zed, DAEX y Pi comparten ~/.agents/skills» y la fecha de verificación de `clients.go`; si `tsExtension` se generaliza, sus comentarios.

**Compatibilidad:** sin migraciones, adaptadores ni valores por defecto para formatos viejos de Hermes u OpenClaw. Se soporta el formato documentado al 2026-12-11.

**Seguridad**
- Ningún secreto se lee, copia ni registra: Hermes guarda claves en `<perfil>/.env` y OpenClaw en su estado; el Manager no abre esos archivos.
- Se escriben solo identificadores y rutas.
- Lo externo es dato: la salida de `openclaw plugins …` se trata como texto y no como instrucciones.
- Los comandos que no son de lectura pasan sin cambios (regla del hook).
- No se desactiva ningún control del agente (D1).
- El plugin lanza `unicorn` **sin shell** (`child_process.spawn` con argumentos), como la extensión de Pi.

**Falla abierta:** un error, una salida vacía, un JSON inválido o más de ~5 s dejan la herramienta como estaba. En Hermes: `fail_closed: false` (el valor por defecto) y `timeout` corto.

**Diagnóstico:** solo con `unicorn_core::dev_log!` y solo en compilaciones de prueba. Comandos, entradas y rutas sí; credenciales y cabeceras, nunca.

**Portabilidad:**
- Windows, Linux y macOS, con `filepath`/`PathBuf` en todas las rutas.
- Hermes corre el comando del hook con `shlex.split` (modo POSIX). En Windows la ruta del binario va con `/` y entre comillas si tiene espacios, porque `\` sería un escape.
- Hermes en Windows nativo queda **sin verificar** (ver «Sin verificar»).

**Tests**
- Todo comportamiento nuevo tiene su test.
- Estado aislado con `UNICORN_HOME` y un home temporal (`environment`); credenciales con `keyring.MockInit()` (ya en `TestMain`); sin red ni binarios reales de Hermes u OpenClaw: el runner de `openclaw` se reemplaza en el test.

**Documentación:** `hook.md`, `instalador.md`, `estado.md` e `index.md` se actualizan en el mismo cambio. Describen el comportamiento actual y sus límites; las decisiones quedan en este spec.

**Autorización**
- Preguntar antes de bajar la dependencia YAML (D2) y antes de instalar Hermes u OpenClaw para la prueba manual: nombre, origen y tamaño.
- Commit y archivo solo con pedido explícito.
- Una duda técnica que aparezca en el paso 00 se pregunta: no se decide sola.

## Diseño

### Hermes Agent

- **Perfiles** (`environment.hermesProfiles`):
  - La carpeta principal es `HERMES_HOME`, o `~/.hermes`.
  - Después, cada `~/.hermes/profiles/<nombre>/` que tenga `config.yaml`. Los perfiles están **adentro** de la principal, no al lado como `~/.codex-b`.
  - `profilesUnder` busca carpetas hermanas del home, así que se agrega una función hermana chica que busca adentro de `profiles/` y reutiliza el mismo criterio `isProfile`. No se toca `profilesUnder`.
  - Se ignora `active_profile`: la ventana muestra todos y la persona elige.
- **Skill:** `profileSkills: "skills"`, una copia por perfil elegido, como Claude Code.
- **Hook** (`hookSpec.profileFile: "config.yaml"`, clase nueva `mergedYAML`), con tres entradas bajo `hooks:`:
  - `pre_tool_call`: `matcher: "terminal|search_files|web_search|web_extract"` y `command: <bin> hook pre-tool --agent hermes`.
  - Post-tool: el evento que elija el paso 00 (`transform_terminal_output` si recibe el comando y la salida; si no, `transform_tool_result` con `matcher: "terminal"`), con `command: <bin> hook post-tool --agent hermes`.
  - `pre_llm_call`, con `command: <bin> hook session-start --agent hermes`.
  - Cada entrada lleva `timeout: 10`. No se escriben `fail_closed` ni `hooks_auto_accept`.
  - Se reconocen como de Unicorn por el comando (`hook … --agent hermes`), igual que hoy en los JSON. Instalar reemplaza solo esas entradas y deja todo lo demás del YAML como estaba. Quitar las borra, y borra la clave del evento solo si quedó vacía.
- **CLI** (`Agent::Hermes`):
  - Lee `tool_name` y `tool_input` del payload (formato parecido al de Claude Code).
  - `terminal` se reescribe y responde `{"action":"modify","args":{…}}`.
  - `search_files`, `web_search` y `web_extract` se niegan con su comando de Unicorn: `{"action":"block","message":…}`.
  - Post-tool responde `{"result": "<texto achicado>"}`.
  - `session-start` responde `{"context": "<guía>"}` solo si `is_first_turn` es `true`; si no, una salida vacía (no-op).
- **Shell de `terminal`:** `Shell::Posix` en Linux y macOS; en Windows, `Shell::Unknown` hasta que el paso 00 diga qué shell usa el backend local.
- **Aviso:** el de D1.

### OpenClaw

- **Perfiles** (`environment.openclawProfiles`): `profilesUnder(".openclaw", "OPENCLAW_STATE_DIR", tiene openclaw.json)`. Es el mismo patrón de carpetas hermanas que Codex (`~/.openclaw-<nombre>`). Si está definido `OPENCLAW_CONFIG_PATH`, el `openclaw.json` del principal sale de esa variable.
- **Skill:**
  - `profileSkills: "skills"`, la carpeta «managed» de cada perfil.
  - OpenClaw también lee `~/.agents/skills`, que llena Codex. Si la misma skill está en los dos lados, gana la de mayor precedencia y no hay conflicto.
  - **No** se usa `~/.agents/skills` como destino: no se puede elegir por perfil, y depende de otros clientes para detectar y desinstalar.
- **Hook:** un plugin propio en `<perfil>/extensions/unicorn/`, con dos archivos:
  - `openclaw.plugin.json`: manifiesto mínimo (`id: "unicorn"`, `configSchema` vacío y lo que pida el paso 00).
  - `index.ts`: lo carga jiti, igual que Pi, sin compilar; si el paso 00 indica otra cosa, `index.js` ESM. La primera línea es la marca `// unicorn: OpenClaw plugin written by Unicorn Manager`. Registra:
    - `before_tool_call` con `matcher: ["exec","grep","find","ls","web_search","web_fetch"]`. Arma el evento al estilo Claude Code con los nombres de OpenClaw (como Pi) y llama a `unicorn hook pre-tool --agent openclaw`. Si la respuesta es Rewrite, devuelve `{ params }`; si es Deny, `{ block: true, blockReason }`.
    - `before_prompt_build`: pide `session-start` una vez por sesión (caché por `sessionId`) y devuelve `appendSystemContext`. El texto es estable, así que no rompe la caché del prompt.
    - Post-tool, solo si D4 lo permite.
  - El Manager escribe la carpeta entera, la reconoce por la marca y al desinstalar la borra. Una carpeta `unicorn/` sin la marca es de la persona y no se toca (`errUnmergeable`, como Pi).
- **Activación:** D3.
- **CLI** (`Agent::OpenClaw`):
  - Formato de Claude Code con los nombres de OpenClaw, como `Agent::Pi`.
  - `exec` se reescribe. `grep`, `find`, `ls`, `web_search` y `web_fetch` se niegan con su comando de Unicorn (`native_search` en `tools.rs`).
  - Si el evento trae `host` distinto de local o gateway, no reescribe (paso 00, punto 5).
- **Aviso:** «OpenClaw: reinicia el gateway (`openclaw gateway restart`) para cargar el plugin».

### Común

- **Registro, detección y desinstalación:**
  - `registry.go`, `detect`, `pruneDeselected` y la vista previa de desinstalar funcionan sin un caso aparte: todo sale de `hookSpec` y de la fila del cliente (regla del spec `desinstalar-y-agentes`).
  - Varios elementos pueden compartir el mismo archivo; la clave de la lista ya es cliente + tipo + archivo.
- **Ventana:** los perfiles se muestran como los de Claude Code y Codex. Sin ventanas emergentes que bloqueen (preferencia de la persona).
- **Identidad de sesión:**
  - OpenClaw corre los comandos desde un **gateway** que vive entre sesiones, y Hermes puede hacer lo mismo.
  - Subir hasta el primer proceso que no es shell confundiría sesiones distintas.
  - El paso 00 busca si exportan una variable de sesión al comando. Si la hay, se suma a `SESSION_VARS`. Si no, queda como limitación conocida de la memoria corta, documentada y sin rodeos.

## Pasos

| Paso | Qué | Estado |
|---|---|---|
| [00](00-formatos.md) | Confirmar formatos, rutas y comportamientos que hoy son supuestos | done |
| [01](01-cli.md) | `--agent hermes` y `--agent openclaw` en el hook (Rust) | done |
| [02](02-perfiles.md) | Perfiles de Hermes y OpenClaw en el Manager | done |
| [03](03-hermes-manager.md) | Hermes: skill, hook YAML y aviso | done |
| [04](04-openclaw-plugin.md) | OpenClaw: plugin, activación y aviso | done |
| [05](05-docs-y-prueba.md) | Documentación, verificación completa y prueba manual | docs y verificación done; prueba manual pendiente |

## Cómo quedó (2026-12-11)

- **Rust** (`hook/agent.rs`, `tools.rs`, `mod.rs`):
  - `Agent::Hermes` y `Agent::OpenClaw`, más `terminal` entre las herramientas de terminal.
  - `Agent::runs_elsewhere`: OpenClaw con `host` `sandbox`/`node` o con `node`.
  - `Agent::starts_session`: Hermes solo con `extra.is_first_turn`.
  - Dos motivos nuevos para no responder: `Pass::NotFirstTurn` y `Pass::RunsElsewhere`.
  - `native_search` recibe la entrada (Hermes `search_files` con `target`). `unicorn-core` no cambió.
- **Manager:**
  - `script.go` reemplaza a `pi.go`: un solo mecanismo de script propio (`scriptHook`, clase `ownScript`) para la extensión de Pi y el plugin de OpenClaw, que suma su manifiesto como archivo compañero.
  - `openclaw.go`: activación con `environment.agentCLI`, inyectable.
  - `yaml.go`: clase `mergedYAML`, con `go.yaml.in/yaml/v3` v3.0.4, que ya estaba en el grafo como indirecta. `go mod tidy` bajó además `gopkg.in/check.v1`, solo para `go.sum`.
  - `hermes.go`: `terminal.backend`.
  - `profiles.go`: `hermesProfiles` con `profilesInside`, `openclawProfiles` y `openclawConfig`.
  - `posixShell` pasó a llamarse `quotedPath`, porque también lo usa Hermes.
  - `removeIntegration` y `removeHookEntries` reciben `environment`, que la desactivación necesita.
- **Desvíos del diseño, aprobados en el paso 00:** Hermes y OpenClaw sin post-tool; los comentarios del plugin en español, salvo la marca.

## Revisión del recorrido (2026-12-11)

Revisión autorizada el mismo día («Te autorizo a aplicar refactors acotados y correcciones dentro de ese alcance»). Se conservan el registro declarativo y las funciones opcionales de `hookSpec`; los ajustes van al punto común más chico:

- **Contrato de `hookSpec` explícito** (`hooks.go`): qué campo usa cada clase de archivo. `deactivate` corría solo en la rama `ownScript` de `removeHookEntries`, aunque `activate` corría para todas; ahora `removeHookEntries` desactiva para cualquier clase y después `removeHookFromFile` despacha por clase.
- **Desactivar sin la CLI:** `disableOpenClawPlugin` callaba la falta de `openclaw` (suponía que entonces no se pudo activar, pero pudo activarse cuando estaba, y el PATH de la ventana puede no ser el de la terminal). Además, un fallo real de la CLI frenaba Aplicar en `pruneDeselected`. Ahora `deactivateHook` avisa en el registro de la operación «si estaba activado, corre `…`» y el hook se quita igual (cumple el paso 04: «o lo informa si `openclaw` no está»).
- **Archivos de terceros:** `scriptHook.remove` hacía `RemoveAll` de `extensions/unicorn/`; ahora borra el script y sus compañeros, y la carpeta solo si quedó vacía.
- **Perfiles anidados:** `profileStates` marcaba `~/.hermes` en la ventana cuando solo `profiles/<nombre>` tenía unicorn (con `insideDir`), y reaplicar instalaba en la principal. Ahora cada entrada cuenta para el perfil más hondo (`owningProfile`).
- **Una regla, un lugar:** `hookSpec.eventsFor` decide los eventos con terminal remota para JSON y YAML (antes solo el YAML la respetaba, y `finishHook` avisaba igual); `hookSpec.callsUnicornByName` decide el comando y el aviso del PATH (antes el aviso salía también para Claude Code y Hermes, que usan la ruta entre comillas).
- **OpenClaw:** `openclawPluginFile` es la única ruta del plugin (la fila y `openclawPluginProfile` la comparten); `openclawProfiles` solo acepta `~/.openclaw-<nombre>`, el único que `--profile` puede nombrar; el paso manual de una carpeta ajena dice que se renombre la carpeta (otro nombre en la misma carpeta no lo carga).
- **Perfil principal fantasma:** `~/.openclaw` se listaba (y quedaba marcado) aunque no existiera, y se instalaba ahí y se activaba con `openclaw plugins enable`; pasaba igual con Claude Code y Codex, y solo MiniMax lo evitaba con un caso aparte. Con autorización de la persona («Sí, hacelo acá»), la regla pasó a `profilesUnder`: sin la variable, una principal que no existe se omite si hay otros perfiles. `minimaxProfiles` perdió su caso aparte.
- **Sin cambio, documentado:** la activación corre en cada aplicación (repara una que falló).

Orden: 00 primero, porque puede cambiar 01, 03 y 04. Después 01 y 02, que son independientes. Por último 03 y 04, que dependen de 01 y 02.

## Verificación

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd installer/frontend && npm ci && npm run check && npm run build
cd installer && gofmt -l . && go vet ./... && go test ./...
```

O `./unicorn_build.ps1 --test`. No se corren benchmarks: este cambio no toca la búsqueda.

## Sin verificar

Todo lo que sigue sale de la documentación y no se probó:
- Hermes en Windows nativo y qué shell usa su backend local de `terminal` ahí.
- La forma exacta de los payloads y respuestas de `transform_terminal_output` y `transform_tool_result` en hooks de shell. Hay PRs recientes que corrigieron que se descartara su salida (NousResearch/hermes-agent#67939 y #129284), así que puede depender de la versión.
- Si OpenClaw carga solo un plugin en `<perfil>/extensions/`, o si hace falta `plugins enable` (D3).
- Por qué el plugin de RTK no interceptaba `exec` (rtk-ai/rtk#1717), y si eso afecta a este diseño.
- Si alguno de los dos exporta una variable de sesión a los comandos.
- **Mediciones pendientes:** el costo por llamada del hook de Hermes (un proceso por herramienta que coincide con el matcher, como en Claude, ~85 ms en Windows) y el del plugin de OpenClaw (un `spawn` por herramienta que coincide).

## Fuentes (consultadas el 2026-12-11)

- Hermes: `hermesagent.com/docs/user-guide/features/hooks` (hooks de shell, consentimiento, allowlist, `hermes hooks`); `…/developer-guide/observer-hooks` (`pre_llm_call`, `is_first_turn`); `…/reference/tools-reference` (`terminal`, `search_files`, `web_search`, `web_extract`); guía de perfiles (`~/.hermes/profiles/<n>/`, `HERMES_HOME`, `-p`).
- OpenClaw: `docs.openclaw.ai/plugins/hooks` y `…/plugins/hooks/tool-policy` (`before_tool_call`, `params`, `block`); `…/plugins/hooks/prompt-and-session` (`appendSystemContext`); `…/cli/plugins/install` y `…/tools/plugin` (manifiesto, `extensions/`, `plugins.entries`); `…/help/environment` y `…/cli` (`--profile`, `OPENCLAW_STATE_DIR`, `OPENCLAW_CONFIG_PATH`); `…/tools/exec` (`host`); referencia de configuración (JSON5); openclaw/openclaw#164355.
