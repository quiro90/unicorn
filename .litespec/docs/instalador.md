# Instalador: Unicorn Manager

`installer/backend/` es el módulo Go (`github.com/quiro90/unicorn/installer`) que compila **`unicorn-manager`**: una aplicación gráfica con **Wails 3** (v3.1.0) y frontend **Svelte 5 + TypeScript** (`installer/frontend/`). No tiene modo terminal ni flags. Todo queda **a nivel usuario**, sin permisos de administrador. No abre bases ni código de Unicorn: usa el binario (`unicorn --version`, `unicorn engine --stop`, `unicorn memory …`) y sus archivos (`stats.json`, `unicorn.toml`). Qué deja en el equipo: [estado.md](estado.md).

## Flujo

Al abrir la copia instalada con una versión numérica, el Manager consulta en segundo plano las releases públicas de `quiro90/unicorn` en GitHub. Envía solicitudes de metadatos sin credenciales, configuración, proyectos ni versión instalada. Recorre las páginas e incluye las prereleases. Compara mayor, menor y parche y ofrece la más alta estrictamente superior que tenga el paquete del sistema y arquitectura, tamaño y SHA-256. La etiqueta completa identifica el paquete. Un sufijo por sí solo no aumenta la versión; con el mismo número se prefiere la etiqueta sin sufijo, cualquiera sea el orden de publicación. Si falla la consulta, el Manager sigue disponible y vuelve a consultar al abrirse. El asistente, la copia externa y las compilaciones `dev` omiten la consulta.

La flecha junto a **Solo local** aparece únicamente si hay una actualización compatible. El primer clic descarga el paquete en una carpeta exclusiva dentro de Descargas, muestra el progreso y comprueba tamaño y SHA-256 antes de extraer el Manager. Mientras descarga, prepara o abre, el botón de cerrar y las demás operaciones muestran un aviso para esperar; Alt+F4 y la barra de tareas no cierran, igual que con cualquier operación. El círculo cambia a una marca de verificación y pulsa salvo que se haya pedido movimiento reducido. El segundo clic consulta qué hacer con los borradores y verifica otra vez el ejecutable. Abre esa copia y luego cierra la ventana instalada. Si falla la descarga o la apertura, se informa el error y se puede reintentar desde la flecha. En la nueva ventana se presiona **Actualizar** y se conserva el flujo habitual de regreso al Manager instalado.

La primera versión que incorpora la flecha se instala manualmente. El relevo entre ventanas requiere verificación nativa en Windows, macOS y Linux. Las pruebas con paquetes locales cubren la selección, integridad y orden de apertura.

1. `main.go` abre la ventana sin marco y registra `ManagerService`. La ventana pide `State()`:
   - sin instalación: **asistente** (Bienvenida → Agentes → Confirmar → Instalación). **Abrir administrador** abre la copia instalada. Si solo falla la apertura, el botón permite reintentarla sin volver a copiar archivos. Una instalación que empezó y no terminó (`State.partial`: hay binario o registro sin `completed_at`) también abre el asistente, en Confirmar, con lo que ya quedó (agentes del registro) y el aviso de que se retoma;
   - con instalación completa y desde otro ejecutable: **Actualizar** si el archivo local trae una versión superior, **Reinstalar** si es igual o si el CLI instalado no responde su versión (así se repara una instalación rota). Una versión inferior queda bloqueada en la ventana y en Go antes de tocar archivos. Se comparan las versiones del CLI instalado y del Manager entrante (`dev` cuenta como la más nueva). `Update()` (`update` en `install.go`) reemplaza los binarios, valida la configuración, reaplica la base, skills y hooks de lo registrado y termina con los modelos. `OpenInstalled()` abre la copia instalada y la ventana de origen se cierra después del lanzamiento;
   - con instalación: el **administrador** (Resumen, Agentes, Estadísticas, Relación de archivos, Configuración, Avanzado; Ctrl+1…6). `app.requestPage(página, pestaña)` abre otra página en una pestaña (Avanzado › Modelos, Avanzado › Archivos y búsqueda).
2. **Instalar** (asistente, `Install`) y **Reaplicar instalación** (`Reapply`, lo aplicado): `newPlan` valida clientes y perfiles (solo detectados) → `install()` (`install.go`), en orden:
   1. versión (no se reemplaza con una inferior) y carpetas `~/.unicorn/{bin,models,tmp}`;
   2. `unicorn engine --stop` (para que el daemon no siga sirviendo la versión anterior), copia del binario y de la **copia del Manager** (`bin/unicorn-manager[.exe]`; no se copia sobre sí misma). Cada ejecutable se reemplaza con `replaceExecutable` (`replace.go`). En Windows un ejecutable en uso no se puede pisar ni borrar, pero sí renombrar: el existente se aparta como `<nombre>.old` (o `.old-N` si ese nombre sigue ocupado) y el nuevo queda con el nombre de siempre. No se termina ningún proceso: los que ya corrían siguen con el viejo y los que arrancan después usan el nuevo. Si la escritura falla, el viejo vuelve a su nombre;
      - **Limpieza silenciosa de los `.old`** (`removeOldExecutables`): un borrado que falla porque el archivo sigue en uso se ignora sin aviso. Se intenta al arrancar el Manager y después de copiar. Si después de copiar queda alguno, se lanza oculto, con prioridad baja y fuera del proceso que actualizó (`startDetached`), el Manager de `bin` con `--cleanup-old`: reintenta cada 30 s y termina cuando no queda ninguno, a las 24 h, o cuando otra actualización lo apartó a él (el limpiador nuevo sigue). Desinstalar borra `bin` entero, `.old` incluidos;
   3. `resetIncompatible`: el CLI recién copiado valida `unicorn.toml` (de una instalación anterior o conservado al desinstalar) y lo vacía si no lo acepta;
   4. `[ui] language` en `unicorn.toml` (conservando el resto), PATH de usuario (`<home>/bin`, siempre: los hooks lo necesitan) y los accesos directos elegidos en Confirmar (`ApplyRequest.shortcuts`: menú del sistema y Escritorio, los dos marcados por defecto). La elección queda en `installations.json` (`shortcuts`; sin ella, los dos) y la respetan Reaplicar y Actualizar; uno desmarcado que existía se borra;
   5. skill en cada cliente, hooks en los que lo soportan (cada uno queda en `installations.json` al escribirse) y `pruneDeselected`: con el mismo escaneo de todos los perfiles que la desinstalación (`detect`), quita la skill y los hooks de unicorn de cada cliente o perfil que no está en el plan, estén o no en el registro, y limpia del registro lo quitado. Queda lo que pertenece a un destino elegido: una carpeta compartida sigue mientras otro elegido la use y un archivo que hubo que completar a mano no se toca;
   6. **los dos modelos Blink**, al final: sin ellos unicorn ya busca con el ranking léxico (`neural.rs` deja el grupo léxico) y la descarga es lo que más falla;
   7. `completed_at` en el registro: recién ahí la instalación cuenta como completa.
3. **Aplicar cambios** (administrador, `Apply`): solo `applySelection` (skills, hooks y lo desmarcado). No detiene el daemon, no copia binarios, no toca PATH ni accesos directos y no revisa modelos: un cambio de agente no depende de la red ni de que unicorn esté en uso. Exige una instalación completa.

Al reemplazar desde otro ejecutable, el CLI recién copiado valida `unicorn.toml` con `settings --check ARCHIVO --compatible`. Un archivo válido conserva sus preferencias. Si su contenido resulta incompatible (por ejemplo, con secciones que esta versión ya no tiene), se recrea con los predeterminados vigentes: sin migración. Un error de acceso o ejecución interrumpe la operación. Los restos de versiones anteriores ([estado.md](estado.md)) quedan como están. Si se restableció el archivo, la ventana muestra su nombre antes de **Abrir administrador**.

Una instalación interrumpida muestra la causa, **Reintentar** (el mismo pedido: lo escrito y lo verificado no se repite) y **Volver al resumen**, que conserva las elecciones del asistente. Cerrar y volver a abrir cualquiera de los dos Manager vuelve al asistente para terminarla. En un reemplazo, **Reintentar la instalación** vuelve a ejecutarlo. La barra completa corresponde a un final exitoso. **Recargar datos** (Estadísticas y Relación de archivos) vuelve a consultar la sección.

4. **Usar:** el agente llama al hook ([hook.md](hook.md)) y corre `unicorn <comando>` ([cli.md](cli.md)).
5. **Desinstalar** (Configuración, con vista previa y confirmación): ver abajo.

## Reglas y excepciones

### Servicio (`service.go`)

- Una operación a la vez (`run` con `TryLock`; la segunda devuelve "hay otra operación en curso"). `Info`/`Warn`/`Progress` llegan como eventos `manager:log` y `manager:progress` (`eventui.go`, un evento por punto porcentual).
- Los errores salen en el idioma de la operación (`lang.text`), salvo los internos de `readTOML` y el detalle de `json_edit.go`.
- Los métodos `Memory*`, `SetLanguage` y `*Advanced*` no pasan por `run`.
- **En la ventana:** en la copia instalada, `app.run(…, place)` muestra cada operación dentro de la página que la lanzó (`OperationInline`: progreso, «Ver detalle» con el registro, «Listo» con los próximos pasos o el error): Aplicar en Agentes, Reaplicar y Desinstalar en Configuración, Revisar modelos en Avanzado › Modelos. No hay diálogos que tapen la ventana: sigue usable, el menú lateral marca la página con un punto de actividad y `app.busy` (operación o versión nueva en curso) deshabilita los botones que lanzan otra operación y la cruz. Si un pedido llega igual (Alt+F4, atajo), avisa y no arranca. Al cerrar con cambios sin aplicar y elegir Aplicar, la ventana va a Agentes para mostrar el progreso. El asistente y la pantalla del Manager externo muestran el registro en su propio panel. Mientras corre una, la ventana no se cierra: el botón propio avisa y Go cancela `WindowClosing` (Alt+F4, barra de tareas) con `ManagerService.working`.
- **Cambios sin aplicar:** `app.agentsDirty` (lo marcado en Agentes distinto de lo aplicado) y el borrador de Avanzado (`app.guard`) forman `app.unsaved`. Agentes tiene un solo **Aplicar cambios** (`ApplyBar.svelte`): el menú lateral marca Agentes con un punto si cambió y el botón queda deshabilitado sin cambios. La ventana se lo pasa a Go con `SetUnsaved`; en `WindowClosing`, `closing()` cancela y emite `manager:close-requested`. Cerrar (cruz, Alt+F4, barra de tareas) con cambios abre `UnsavedDialog` (nombra las secciones con cambios): Cancelar, Descartar o Aplicar (cierra solo si salió bien). Salir de Avanzado con cambios sin guardar pregunta lo mismo (`app.requestPage`); en Agentes lo marcado se conserva entre páginas. Cada pantalla tiene un solo Aplicar o Guardar, arriba.

| Método | Qué hace |
|---|---|
| `State()` | `currentState` (`state.go`): instalado (completo), a medias (`partial`), versión, idioma, los 17 clientes (`hook`, `skill`, detectado, elegido y, si tienen perfiles, `profiles` con los encontrados y los elegidos: hoy Claude Code, Codex, MiniMax Code, Hermes Agent y OpenClaw), la nota de cada cliente, PATH, acceso directo, rutas y tamaño de los modelos. Lo elegido sale del registro; sin instalación (o si una cortada no llegó a los agentes), de las carpetas del home (o Claude Code). |
| `Install`, `Apply`, `Reapply()` | Instalar (asistente), aplicar lo elegido (administrador) y reparar con lo aplicado. Devuelven `Result.next`: los próximos pasos por agente. |
| `UninstallPreview()`, `Uninstall()` | Lo que se borra, agrupado y con tamaño; `uninstall()` (la ventana ya confirmó, con "Cancelar" por defecto). |
| `VerifyModels()` | Comprueba el sha256 y descarga lo que falte. |
| `SetLanguage` | El idioma, desde Configuración; solo se escribe con instalación. |
| `SetUnsaved`, `Update`, `OpenInstalled` | Cambios sin aplicar para el cierre del sistema; actualizar desde otro ejecutable (arriba; `Result.reset` y `Result.next`). |
| `Stats()`, `Diagnostics()` | Lectura de `stats.json` y estado de la instalación. |
| `Memory*` | Página Relación de archivos (abajo). |
| `AdvancedSettings`, `SetAdvanced`, `ResetAdvanced` | Página Avanzado (abajo). |

### Clientes, skill y hooks (`clients.go`, `profiles.go`, `skill.go`, `hooks.go`)

- **Tabla única:** cada fila de `clients` tiene la carpeta de skills, la variable que mueve su configuración (`COPILOT_HOME`, `GEMINI_CLI_HOME`, `QWEN_HOME`, `PI_CODING_AGENT_DIR`), su detector de perfiles (`profiles`, `nil` si no tiene; sumar uno es completar ese campo, y `ApplyRequest.profiles`, `Plan.Profiles` y la ventana lo toman por nombre de cliente), su hook (`hookSpec`) y el aviso para la persona (Codex `/hooks`, Copilot y Qoder reinicio, Pi reinicio o `/reload`, Hermes aprobar el hook, OpenClaw reiniciar el gateway y autorizar la guía).
- **Próximos pasos:** el aviso de cada cliente se ve en su tarjeta (marcada) y, al terminar Instalar, Aplicar, Reaplicar o Actualizar, en «Próximos pasos» (`NextSteps.svelte`) si su hook se escribió en esa operación. Un archivo que no se puede fusionar (JSONC, forma inesperada) no se toca y aparece ahí como paso manual con la ruta, el bloque y **Copiar**; con uno así, la pantalla final dice que falta un paso. Agregar un cliente es agregar una fila; `TestClientTargets` fija los destinos de los 17. Un hook que necesita un paso del cliente después de escribirse (`hookSpec.activate`: OpenClaw activa su plugin con su CLI) lo corre en cada Aplicar o Reaplicar, aunque el hook ya estuviera (repara una activación fallida); si falla, el paso manual trae el comando. `hookSpec.deactivate` lo revierte antes de quitar el hook, en cualquier clase de archivo; si falla, también sin la CLI, se avisa el comando en el registro de la operación y el hook se quita igual.
- **Skill:** `skills/unicorn/SKILL.md` tal cual, en **todos** los clientes con carpeta de skills (también los que tienen hook): su cuerpo es la guía de `session-start`. Codex, Zed, DAEX (antes ADE) y Pi comparten `~/.agents/skills`: se escribe una vez y el registro anota a cada cliente elegido. Devin Local usa `%APPDATA%\devin\skills` en Windows y `~/.config/devin/skills` en Linux y macOS. Pi recibe además su hook como extensión TypeScript (`hook.md`). OpenClaw también lee `~/.agents/skills`, pero su skill va en `<perfil>/skills`: se elige por perfil y no depende de otro cliente.
- **Perfiles:** Claude Code: `$CLAUDE_CONFIG_DIR` (o `~/.claude`) más todo `~/.claude*` con `.claude.json` (el de `~/.claude` es `~/.claude.json`); hooks en `<perfil>/settings.json` y skill en `<perfil>/skills`. Codex: `$CODEX_HOME` (o `~/.codex`) más todo `~/.codex*` con `config.toml`; hooks en `<perfil>/hooks.json`, skill en `~/.agents/skills`. Regla común de los perfiles hermanos (`profilesUnder`: Claude Code, Codex, MiniMax Code y OpenClaw): la principal sin variable que no existe se omite si hay otros perfiles, para que la selección inicial no cree una que la persona nunca usó; sola, o nombrada por la variable, se lista igual.
- **MiniMax Code:** la skill va en `<perfil>/skills` y los hooks en `<perfil>/hooks.json` (archivo nuevo con permisos 0600 en Unix). Si la configuración existente desactiva los hooks o carece de `enabled: true`, se ofrece un paso manual para evitar activar comandos ajenos. La raíz principal sigue `MINIMAX_DATA_DIR`, luego `MAVIS_DATA_DIR` y finalmente `~/.minimax`. El Manager reconoce perfiles adicionales `~/.minimax-*` con `config.yaml`; si solo hay perfiles con nombre, `~/.minimax` no se lista (regla común de `profilesUnder`).
- **Antigravity:** App, CLI e IDE comparten `~/.gemini/config/skills` y `~/.gemini/config/hooks.json`. El Manager fusiona los eventos bajo `unicorn`. No toca los hooks del proyecto ni la configuración de Gemini CLI.
- **Hermes Agent:** `$HERMES_HOME` (o `~/.hermes`) más cada `<principal>/profiles/<nombre>` con `config.yaml` (los perfiles van **dentro** de la principal: `profilesInside`); skill en `<perfil>/skills` y hooks en `<perfil>/config.yaml` (YAML, `yaml.go`). `active_profile` no se usa: la ventana muestra todos. Para marcar en la ventana los perfiles instalados, cada entrada del registro cuenta para el perfil más hondo que la contiene (`owningProfile`): instalar solo en `profiles/<nombre>` no marca la principal.
- **OpenClaw:** `$OPENCLAW_STATE_DIR` (o `~/.openclaw`) más cada `~/.openclaw-<nombre>` (`openclaw --profile <nombre>`, nombre no vacío; otra carpeta `~/.openclaw*` no se puede nombrar con `--profile` y no cuenta) con `openclaw.json` (`OPENCLAW_CONFIG_PATH` mueve el de la principal); skill en `<perfil>/skills` y plugin en `<perfil>/extensions/unicorn/`.
- **Detección** (`clientDetected`, siempre por la raíz efectiva): Claude Code, Codex, MiniMax Code, Hermes Agent y OpenClaw por cualquiera de sus perfiles; los otros que comparten `~/.agents/skills`, por su carpeta propia (`detectDir`): DAEX por `~/.daex`, Pi por `~/.pi/agent` (o `PI_CODING_AGENT_DIR`) y Zed por su configuración (`%APPDATA%\Zed`, `~/.config/zed`). OpenCode requiere `~/.config/opencode`. Copilot, Gemini y Qwen comprueban la raíz efectiva que usarán al instalar.
- **Hooks:** qué evento y matcher escribe en cada cliente, y el formato del grupo: [hook.md](hook.md).
- **Fusión mínima** (`json_edit.go`): edita por posición sin reformatear lo demás y escribe de forma atómica, sin respaldo (`rewriteFile`). JSONC o estructura inesperada: no se toca y se muestra la entrada para agregar a mano. Al quitar los hooks, un archivo que queda solo con un objeto `hooks` vacío (o `{}`) se borra; cualquier otra clave lo conserva. El YAML de Hermes (`yaml.go`) se edita por nodos (conserva claves, orden y comentarios; la sangría queda en 2 espacios) y nunca se borra. El JSON5 de OpenClaw no se edita: lo cambia su CLI.

### Registro y desinstalación (`registry.go`, `uninstall.go`)

- `installations.json`: `completed_at` (cuándo terminó la última instalación completa; `null` si quedó a medias), `shortcuts` (accesos elegidos) e `items` con `client`, `kind` (`skill`, `hook`, `shortcut`), `file` e `installed_at`; la clave es cliente y archivo (una skill compartida tiene una entrada por cliente). Al leer se descarta lo que ya no tiene unicorn.
- **Detección** (`detect`): el registro más un escaneo de skills y hooks en **todos** los perfiles.
- **Grupos de `<home>`** (`dataGroup`, la misma clasificación para la vista previa y el borrado): `memory` (`memory/`), `config` (`unicorn.toml`), `models` (`models/`), `stats` (`stats.json`, `stats.lock`), `legacy` (los restos de versiones anteriores, `legacy.go`: `apis.toml`, `memory/sessions*`, `memory/calibrate/`, `memory/llama-server.log`, `llama/`, `models/gemma*`, `tmp/sources.db`) y `always` (todo lo demás: `bin/`, `installations.json`, `tmp/`, `after/`, `logs/`, `run/` y cualquier ruta no clasificada; conservar es explícito).
- **Vista previa** (`UninstallPreview`): integraciones y accesos, entrada del PATH, la exploración en curso, si quedó la tarea programada de una versión anterior (`legacyTask`) y el tamaño de cada grupo. El diálogo de Configuración muestra **Conservar** con casillas marcadas por defecto (Relación de archivos, Configuración, Modelos y Métricas, con su tamaño), **Siempre se quita** con lo demás y, solo si hay restos de versiones anteriores, **Borrar restos de versiones anteriores**, una casilla aparte desmarcada (`UninstallKeep.cleanLegacy`) que también dice que las claves de esas versiones se borran desde el administrador de credenciales del sistema.
- **Desinstalar** (`Uninstall(UninstallKeep)`) quita siempre skills, grupos de hooks y accesos directos de todos los clientes y perfiles y la entrada del PATH; con `cleanLegacy`, también la tarea programada vieja y los restos de `<home>`. Termina la exploración en curso con lo que lanzó (su PID sale de `unicorn memory status`) y detiene el daemon. Sin nada que conservar borra `~/.unicorn` entero, también si solo quedó la carpeta; si no, borra cada archivo de los grupos no marcados y de `always`, las carpetas que quedan vacías y `bin/` al final, y lo marcado queda tal cual (los restos sin `cleanLegacy` cuentan como conservados). Si algo falla sigue con lo demás y lo informa. En Windows, si corre la copia, programa el borrado de la carpeta (`<home>`, o solo `bin/` si se conserva algo) con un `cmd` desacoplado (`selfremove_windows.go`) y la ventana pide cerrarse.
- **Reinstalar sobre lo conservado:** sin `bin/unicorn` ni `installations.json`, el asistente abre como instalación nueva. Lo conservado se usa si se lee y aplica: `resetIncompatible` vacía la configuración que el CLI nuevo no acepta, los modelos se verifican por sha256 (lo que no coincide se descarga), `stats.json` de otra versión o dañado empieza de cero (`stats/store.rs::load_from`) y una base de relaciones de otro esquema se descarta (`memory/db.rs::Store::open`).

### Relación de archivos (`memory.go`, `views/Memory.svelte`)

- Una sola página, sin pestañas. Todo pasa por `unicorn memory …` (JSON).
- **Explorar** lanza `unicorn memory explore` desprendido (`startDetached`: en Windows sin ventana, grupo propio, prioridad baja y fuera del job si se puede, y si el job no lo deja, adentro; en Unix `setsid` y prioridad 10) y lee el avance cada segundo; cerrar el Manager no la corta. **Cancelar** termina el proceso con lo que lanzó (`killTree`: en Windows `taskkill /T /F`; en Unix su grupo de procesos, que encabeza por `setsid`; `TestKillTreeEndsTheChildren`, con procesos reales).
- La página es para ver y actuar: métricas, explorar, vaciar y la lista de proyectos. El tope se muestra en texto con un enlace «Ajustar en Avanzado» (`app.requestPage('advanced', 'files')`).
- Tope entre 300 y 1024 MB en `[memory] relations_mb` (clave del catálogo, se ajusta en Avanzado › Archivos y búsqueda). Vaciar, excluir, incluir o eliminar proyectos y borrar desde **Controlar** (por ruta, páginas de 25, borrar un archivo o una relación) se bloquean durante una exploración. Detalle en [memoria.md](memoria.md).
- **Lista de proyectos** (`components/ProjectList.svelte`; la vista pone los textos y las llamadas). El ícono de carpeta marca la fila y la cabecera actúa sobre lo marcado (`lib/projects.svelte.ts`):
  - **Marcar todos** marca lo filtrado; si ya estaba todo marcado, lo desmarca. Cambiar el filtro no desmarca: los botones cuentan todo lo marcado.
  - **Excluir** afecta a los marcados que no están excluidos. Si todos lo están, el botón es **Incluir**. El tachito elimina los marcados, y un excluido deja de estarlo.
  - Se habilitan desde un marcado y se bloquean durante una exploración. Excluir y eliminar piden confirmación con todas las rutas, también las que el filtro oculta. Incluir no borra nada y no pregunta.
  - Cada acción es una sola llamada con todos los proyectos (`memoryProjects`): se aplica a todos o a ninguno. Si falla, lo marcado queda. Una selección que no entra en la línea de comandos de Windows (`maxListArgs`) se rechaza.
- La lista de proyectos tiene un filtro en vivo en el cliente (`lib/filter.ts`): no distingue mayúsculas ni tildes, `\` vale como `/`, y cada palabra se busca en cualquier orden, tal cual o como letras en orden (`uncrn` → `unicorn`). **Controlar** abre un popup `Modal size="large"`; un «¿Borrar…?» se abre encima. La lista del popup (`lib/listing.svelte.ts`) solo muestra la respuesta del último pedido: una que llega tarde, de otro proyecto o filtro, se ignora.

### Ventana (`App.svelte`, `components/TitleBar.svelte`, `components/Modal.svelte`)

- `.main` es una grilla de dos filas: la barra de título (panel fijo, a todo el ancho) y `.scroll`, lo único que se desplaza; la barra de scroll empieza debajo de la barra. Los botones de ventana van contra el borde derecho, «Unicorn › sección» a 14px del izquierdo y el acceso a **Unicorn Hub** (`https://hub.unicornhub.cloud/`, abierto con `Browser.OpenURL`) centrado entre ambos sin interferir con el arrastre ni el doble clic. El contenido (`.inner`, máx. 1200px más `--gutter`) va centrado. Se arrastra (`--wails-draggable`) y el doble clic maximiza.
- `Modal`: cruz, `Esc` y clic en el fondo cierran (solo el diálogo de arriba). Tamaños `normal`, `wide` y `large` (`min(80vw, 1100px)` fijo, alto hasta 80vh); encabezado y pie quedan fijos y solo el cuerpo scrollea. El snippet `tools` va en el encabezado, entre el título y la cruz: ahí va el buscador compacto de Controlar, que no scrollean con la lista. El subtítulo (la ruta del proyecto) ocupa una línea con «…» y la ruta completa en el `title`.

### Resumen y Estadísticas

- Resumen: carrusel de dos carteles en la cabecera (alterna cada 5 s entre el espacio de trabajo local y un cartel inverso con `assets/unicorn.pet.runner.png` y **Conectar MCP** hacia `https://hub.unicornhub.cloud/`, con pausa al pasar el mouse o enfocar, respeto por movimiento reducido y puntos debajo), métricas, **Uso** (% de tokens ahorrados frente a lo que habría recibido el agente, consultas, tiempo medio y caché; solo si hay `stats.json`), **Estado de instalación** (CLI y Blink, que lleva a Avanzado › Modelos) y el acceso rápido a Relación de archivos. No se muestran funciones que no existen.
- Estadísticas (`views/Stats.svelte`): **Recargar datos** junto al título y, debajo, el proyecto a mostrar en su propia fila a todo el ancho (`components/ProjectPicker.svelte`), así una ruta larga no saca nada de la pantalla. Se escribe en el mismo campo para filtrar con el filtro aproximado de Relación de archivos (`lib/filter.ts`; `rank` pone primero lo que contiene lo escrito tal cual); «Todos los proyectos» es el valor por defecto y queda siempre primero. Cada opción muestra la carpeta y la ruta completa cortada con «…». Teclado: flechas, Enter, Esc. Un clic en una fila de la tabla «Por proyecto» también lo cambia.

### Avanzado (`advanced.go`, `views/Advanced.svelte`, `lib/advanced/`)

- Pestañas **Salida**, **Archivos y búsqueda** y **Modelos**. Las dos primeras salen del `tab` del catálogo (`output`, `files`), con grupos por `group` y la advertencia fija arriba: modificar solo si se sabe qué hacen. La vista junta en un grupo las claves seguidas, así que el orden de `config::BOUNDS` es el de la pantalla y cada grupo va en un solo bloque (lo controla un test).
  - **Salida:** Salida (resultados con contenido, piso y techo de tokens, porcentajes), Anexos («related») y Ejecución (archivos que se ordenan, líneas que se analizan, tiempo de la herramienta).
  - **Archivos y búsqueda:** Prioridad por archivo (pesos de tests, generados y documentación; ocultar lo que no tiene relación), Exclusiones, Búsqueda sin resultado, Motor semántico y Relación de archivos (archivos sugeridos, tope, memoria corta).
  - **Modelos** es del Manager (`components/BlinkModels.svelte`): los dos Blink («Requerido»: estado, carpeta e integridad SHA-256) y **Revisar modelos** (`VerifyModels`, con su progreso en la pestaña).
- Cada fila: nombre en lenguaje común y una línea de qué afecta (textos es/en por clave en `lib/advanced/labels.ts`); el nombre técnico, el rango y el valor por defecto en el `title` del nombre, y la clave al pasar el mouse. Pesos con deslizador, exclusiones una por línea. Los cambios quedan en borrador hasta **Guardar** (arriba, junto al título, con «Descartar cambios»); restablecer por fila (los demás cambios sin guardar quedan) o todo (con confirmación). Guardar manda todo junto: si Rust rechaza un valor, no se guarda nada y se avisa.

- `AdvancedSettings` corre `unicorn settings`: el catálogo de Rust (`config::catalog`) con clave, pestaña, grupo, unidad, tipo (`int`, `float`, `globs`), rango, paso, valor por defecto y valor del `unicorn.toml` del usuario. El Manager no repite rangos ni pasos: el campo numérico avanza de a `step`.
- `SetAdvanced` (`sección.clave` → valor) y `ResetAdvanced` (claves; vacío = todas) solo tocan claves del catálogo. Escriben el archivo entero en `unicorn.toml.check`, lo validan con `unicorn settings --check` y recién entonces lo renombran: lo que Rust rechaza no llega al archivo y su mensaje vuelve a la ventana. Un entero llega de la ventana como `float64` y se escribe como entero.

### Estadísticas, diagnóstico y modelos

- `stats.go` lee `stats.json` **sin escribirlo** (`v: 2`): totales y por proyecto.
  - Cifras: consultas, búsquedas, tiempo medio, histograma de 16 rangos, % de caché e indexaciones.
  - Tokens: entregados al responder (sin el hook); crudo, ahorrados y % de todos los tipos; y `kinds`, una fila por tipo con llamadas, en el orden de `statsKinds`.
  - `statsUsage` es la única cuenta de ahorro en Go; los porcentajes se calculan ahí (`finish`), no en las vistas.
  - Sin archivo → `reason: missing`; otra versión o JSON inválido → `reason: format`.
  - No hay datos por día ni por agente.
- Estadísticas (`views/Stats.svelte`): un selector **Todos | proyecto** en la cabecera, o un clic en la fila del proyecto, elige qué cifras mostrar (el total y cada proyecto traen lo mismo). Muestra la tabla **Por tipo** (llamadas, sin Unicorn, entregados, ahorrados, %) y **Por proyecto**.
- `diagnostics.go`: `unicorn --version` (tope de 5 s), si existen binario, Manager, `unicorn.toml`, `stats.json` y los dos accesos directos, PATH, y por modelo si están sus archivos con el tamaño del catálogo (el sha256 lo comprueba `VerifyModels`). El estado del daemon no se informa.
- Catálogo embebido `models.json`: `blink-code-16M` (~63 MB) y `blink-multilingual-64M` (~255 MB; MB de 1.048.576 bytes, como en la pantalla), revisión fija de Hugging Face, tamaño y sha256 por archivo. Se descarga a `<archivo>.part` y se renombra solo si el sha256 coincide; lo correcto se reutiliza.

### PATH y accesos directos (`path*.go`, `shortcut*.go`)

- PATH: `HKCU\Environment\Path` en Windows (conserva `REG_EXPAND_SZ` y avisa a las ventanas abiertas); una línea con `# unicorn` en el rc del shell en Unix (zsh, bash, fish o `.profile`).
- Accesos directos, los elegidos en el asistente (quedan en el registro y la desinstalación los borra): el menú del sistema y el Escritorio. Diagnóstico muestra uno no elegido como «no elegido». Windows: `Unicorn Manager.lnk` en el Menú Inicio y en el Escritorio real (`KnownFolderPath(FOLDERID_Desktop)`, respeta la redirección a OneDrive), con COM `WScript.Shell` vía `go-ole` en un hilo propio. Linux: `unicorn-manager.desktop` (ejecutable) en `$XDG_DATA_HOME/applications` y en `XDG_DESKTOP_DIR` (`user-dirs.dirs`, si no `~/Desktop`; `xdgDesktopDir`). macOS: un `.app` mínimo en `~/Applications` y otro en `~/Desktop`.

## Compilación

`unicorn_build.ps1` (Windows PowerShell 5.1 o pwsh 7; CI lo usa en los tres sistemas) y `unicorn_build.sh` (bash 3.2+, Linux y macOS), en la raíz, con las mismas flags (`--help`): avisan qué herramienta falta (cargo; sin `--core`, go y npm) antes de empezar, compilan unicorn release a `out/`, copian `unicorn[.exe]` y `skills/unicorn/SKILL.md` a `installer/backend/payload/`, corren `npm ci` (solo si cambió el lock) y `npm run build` en `installer/frontend/` (Vite escribe en `installer/backend/dist/` para que Go pueda embeber la interfaz) y `go build` desde `installer/backend/` → `out/unicorn-manager[.exe]` (`-H windowsgui` en Windows). `--core` compila solo unicorn; `--test` corre antes las verificaciones de Rust (y, sin `--core`, `svelte-check`, `npm test`, `gofmt`, `go vet`, `go test` y `node --test npm/test/*.test.mjs`) y no compila si fallan; `--clean` borra `out/`, `target/release` y lo intermedio antes y lo intermedio después; `--purge` corre `cargo clean` al terminar (sin él, avisan si `target/` pasa de 10 GB); `--bench` corre `unicorn admin eval` sobre `tests/fixtures` con `UNICORN_STATS=0`; `--package` arma el paquete de release (lo usa CI). Diagnóstico, solo para probar: `--debug` (= `--dev-log`, registro en `~/.unicorn/logs/dev.jsonl`) compila el núcleo con esa feature (sin `--core`, el Manager lo embebe), `--test` corre clippy y los tests sin y con ella, y no se combina con `--package` ([benchmarks.md](benchmarks.md#features-de-compilación-para-medir)). La versión que se graba en el Manager (`-X main.version`) es la de `Cargo.toml` (`vX.Y.Z`) salvo que `--version` diga otra compatible; la barra de título la muestra en su propia burbuja, junto a «Solo local» (sin los scripts, `dev`).

- No hace falta `wails3` para compilar: los bindings TS están versionados en `installer/frontend/bindings/`. Se regeneran con `wails3 generate bindings -clean -ts -i -d ../frontend/bindings` (desde `installer/backend/` con la interfaz compilada) cuando cambia `ManagerService` o sus tipos.
- Logo: `assets/unicorn.logo.png` (cuadrado, de 256 px o más) es la única fuente. En Windows, los scripts generan en cada compilación `rsrc_windows_{amd64,arm64}.syso` con `go run ./cmd/syso ../../assets/unicorn.logo.png` desde `installer/backend/` (ícono del `.exe`, más el manifiesto y la versión de `build/windows/`); sin los scripts, `go build` da un `.exe` sin ícono. Los scripts copian además el logo a `installer/backend/payload/unicorn.png` (ícono del `.desktop` de Linux), y la interfaz lo importa de `assets/` (`Logo.svelte`). En Linux, cgo con `libgtk-4-dev` y `libwebkitgtk-6.0-dev`.
- No se versionan `out/`, `installer/backend/payload/` (salvo su `README.md`), los `.syso`, `installer/backend/dist/` ni `installer/frontend/node_modules/`. Para la interfaz: `wails3 dev`.

## Publicar una versión

1. Subir `version` en `Cargo.toml` (`[workspace.package]`), los demás archivos que la llevan y los dos changelogs. El tag `vX.Y.Z` tiene que coincidir: los scripts rechazan una diferencia. Admite un sufijo de pre-release, como `-rc.1`.
2. Con el commit en `main`, crear y subir el tag, y lanzar el workflow a mano (subir el tag no lo dispara):

   ```
   git tag vX.Y.Z
   git push origin vX.Y.Z
   gh workflow run release.yml --ref vX.Y.Z
   ```

`.github/workflows/release.yml` corre las verificaciones de Rust, del frontend, de Go y de `npm/` en Windows, Linux y macOS; si pasan, arma los paquetes de los tres sistemas en amd64 y arm64, los publica en GitHub con `SHA256SUMS.txt` y a continuación corre `publish-npm` para publicar automáticamente los 6 paquetes de plataforma (`@unicornhub/unicorn-<os>-<arch>`) y `@unicornhub/unicorn` directamente en `latest` con `--provenance` (`npx @unicornhub/unicorn@latest`).

- **Autenticación en npm:** para la primera publicación (que crea los 7 paquetes en npm), configurar el secret `NPM_TOKEN` (Granular Access Token de `unicornhub`) en GitHub Actions. Una vez creados los 7 paquetes, se puede activar **Trusted Publishing (OIDC)** en npmjs.com para `release.yml` y borrar `NPM_TOKEN` sin editar el workflow.
- **Paquete `npm/`:** Node puro sin `node_modules`. `npm/lib/platforms.mjs` define los 6 targets (Linux con `libc: ["glibc"]`), `npm/bin/unicorn-manager.mjs` se expone como `bin: unicorn-manager` (para no pisar `unicorn` si alguien corre `npm i -g`), `npm/prepare.mjs` valida la versión contra `Cargo.toml` y `SHA256SUMS.txt`, extrae los binarios (ZIP en Node puro, `.tar.gz` con `tar`, `0755` en Unix) y arma `out/npm/`, y `npm/publish.mjs` publica en orden omitiendo versiones ya presentes en el registry.

## Dónde está el código

Las rutas de la tabla son relativas a `installer/backend/`. La interfaz está en `installer/frontend/src/`.

| Archivo | Qué |
|---|---|
| `service.go`, `state.go`, `eventui.go` | lo que llama la ventana, la foto de `State` y los eventos |
| `plan.go`, `install.go`, `uninstall.go`, `version.go` | validación del pedido, instalación, desinstalación y comparación de versiones |
| `clients.go`, `profiles.go`, `models.go` (`models.json`) | catálogos: clientes (y sus perfiles detectados) y modelos |
| `binary.go`, `skill.go`, `hooks.go`, `json_edit.go`, `unicorn_toml.go` (`writeChecked`), `registry.go` | lo que se escribe en el equipo |
| `memory.go`, `stats.go`, `diagnostics.go` | pestañas que leen de Unicorn |
| `legacy.go`, `schedule.go` | restos de versiones anteriores: qué archivo lo es y la tarea programada vieja (detectar y quitar) |
| `cli.go` | corre el `unicorn` instalado (`env.cli`: corto, 30 s; desprendido; terminar) y lee su JSON. Cada comando y qué hacer si falla quedan en quien lo pide |
| `environment.go`, `fsutil.go` (escritura atómica, JSON, `rewriteFile`), `path*.go`, `shortcut*.go`, `proc_*.go`, `selfremove_*.go`, `locale_*.go`, `lang.go` | entorno inyectable y diferencias por sistema |
| `cmd/syso` | genera los `.syso` de Windows desde el logo (lo corren los scripts) |

De la interfaz, en `src/lib/`:

| Archivo | Qué |
|---|---|
| `app.svelte.ts` | estado único de la ventana: página, operación en curso, avisos, apertura de Unicorn Hub y cierre |
| `carousel.svelte.ts` | rotación automática cada 5 s, pausa en hover/foco y movimiento reducido para el carrusel de Resumen |
| `navigation.ts` | páginas: orden (Ctrl+1…6), ícono y nombre |
| `selection.ts` | lo marcado en Agentes y el asistente: cómo sale del estado, si difiere de lo aplicado y el pedido a Go |
| `projects.svelte.ts` | los proyectos marcados en Relación de archivos: qué se ve, qué está marcado y a cuáles les toca cada acción |
| `format.ts` | números, tamaños, fechas, avance e iniciales |
| `advanced/labels.ts`, `advanced/values.ts`, `advanced/draft.svelte.ts` | Avanzado: textos, rango y el borrador con su guardado |

**Tests:** `environment` inyecta `home`, `userHome`, `getenv`, `payload`, `path`, `models`, `stopEngine`, `self`, `shortcutDir`, `desktopDir`, `launch`, `version`, `cli`, `agentCLI` y `schedule` (los comandos del sistema se anotan), así que no tocan el entorno real ni la red. En Windows crean un `.lnk` real en una carpeta temporal. `UNICORN_HOME` es solo para tests.

## Sin verificar

- Los recorridos del spec archivado `2612072000-manager-aplicar-y-recuperar` en la ventana real: aplicar con `unicorn.exe` en uso y sin red, instalación cortada en la descarga y reabierta desde los dos Manager, próximos pasos de Codex/Qoder/Copilot y de un JSONC, desinstalar con una exploración corriendo, avisos por sección.
- Quitar la tarea programada vieja en Linux y macOS reales (systemd, launchd) al borrar los restos.

- La ventana real en Windows: instalar con teclado, modificar desde la copia, accesos directos elegidos, desinstalar con autoborrado conservando datos y reinstalar encima (la interfaz se revisó en un navegador con un servicio simulado).
- Linux y macOS en una máquina real (incluido el `.app`).
- `unicorn.exe` bloqueado por un cliente abierto; instalar encima con el daemon vivo en Windows.
- Excluir, incluir y eliminar varios proyectos de Relación de archivos en la ventana real.
- Los hooks en cada cliente real.
- La pantalla Avanzado en la ventana real (guardar, restablecer, error de rango, las tres pestañas y Revisar modelos), el cierre bloqueado (botón, Alt+F4 y barra de tareas), la tarjeta Uso del Resumen y la casilla de restos de versiones anteriores al desinstalar: se revisa con el próximo release.
- La versión nueva desde la barra en una máquina real (spec archivado `manager-release-updates`): el relevo de dos ventanas con paquetes locales en Windows, macOS y Linux (descargar, abrir, cerrar la vieja, **Actualizar** enseguida, reabrir sin oferta, cancelar con un cambio sin guardar y reintentar una apertura fallida), y el tiempo real de la consulta al abrir.
- Las operaciones dentro de su página (Aplicar, Reaplicar, Desinstalar, Revisar modelos) y los controles deshabilitados con `app.busy` en la ventana real; el test del frontend cubre solo la descarga de la versión nueva.
- El botón **Unicorn Hub** en la barra superior (centrado, tema claro/oscuro, arrastre y apertura del navegador) y el carrusel de Resumen (transición, pausa con mouse y puntos) en la ventana real.
- La primera publicación real en npmjs.com desde `release.yml` (`NPM_TOKEN` / Trusted Publishing) y la ejecución real de `npx @unicornhub/unicorn@latest` en Windows, macOS y Linux.
