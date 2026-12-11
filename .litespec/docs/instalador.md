# Instalador: Unicorn Manager

`installer/` es un módulo Go (`github.com/quiro90/unicorn/installer`) que compila **`unicorn-manager`**: una aplicación gráfica con **Wails 3** (v3.1.0) y frontend **Svelte 5 + TypeScript** (`installer/frontend/`). No tiene modo terminal ni flags. Todo queda **a nivel usuario**, sin permisos de administrador. No abre bases ni código de Unicorn: usa el binario (`unicorn --version`, `unicorn engine --stop`, `unicorn memory …`) y sus archivos (`stats.json`, `unicorn.toml`). Qué deja en el equipo: [estado.md](estado.md).

## Flujo

1. `main.go` abre la ventana sin marco y registra `ManagerService`. La ventana pide `State()`:
   - sin instalación: **asistente** (Bienvenida → Agentes → Servicios API → Confirmar → Instalación). **Abrir administrador** abre la copia instalada. Si solo falla la apertura, el botón permite reintentarla sin volver a copiar archivos. Una instalación que empezó y no terminó (`State.partial`: hay binario o registro sin `completed_at`) también abre el asistente, en Confirmar, con lo que ya quedó (agentes del registro, proveedores con clave) y el aviso de que se retoma;
   - con instalación completa y desde otro ejecutable: **Actualizar** si el archivo local trae una versión superior, **Reinstalar** si es igual o si el CLI instalado no responde su versión (así se repara una instalación rota). Una versión inferior queda bloqueada en la ventana y en Go antes de tocar archivos. Se comparan las versiones del CLI instalado y del Manager entrante (`dev` cuenta como la más nueva). `Update()` (`update` en `install.go`) reemplaza los binarios, valida las configuraciones, reaplica la base, skills y hooks de lo registrado (claves y `apis.toml` quedan) y termina con los modelos. `OpenInstalled()` abre la copia instalada y la ventana de origen se cierra después del lanzamiento;
   - con instalación: el **administrador** (Resumen, Agentes, Servicios API, Estadísticas, Memorias, Instalados, Configuración, Avanzado; Ctrl+1…8). `app.go(página, pestaña)` abre otra página en una pestaña (Memorias › Sesiones, Instalados › Programas).
2. **Instalar** (asistente, `Install`) y **Reaplicar instalación** (`Reapply`, lo aplicado): `newPlan` valida clientes, perfiles (solo detectados), proveedores y lo que se quita → `install()` (`install.go`), en orden:
   1. versión (no se reemplaza con una inferior) y carpetas `~/.unicorn/{bin,models,tmp}`;
   2. **claves** primero: es lo único escrito a mano y no se recupera del equipo si algo falla después;
   3. `unicorn engine --stop` (en Windows un binario en uso no se puede pisar), copia del binario y de la **copia del Manager** (`bin/unicorn-manager[.exe]`; no se copia sobre sí misma);
   4. `[ui] language` en `unicorn.toml` (conservando el resto), PATH de usuario (`<home>/bin`) y acceso directo en el menú del sistema y en el Escritorio, siempre (los hooks necesitan el PATH y el acceso directo es la forma de abrir el Manager instalado, el único que se usa);
   5. `apis.toml`, skill en cada cliente, hooks en los que lo soportan (cada uno queda en `installations.json` al escribirse) y `pruneDeselected` (quita skill y hooks registrados que no se volvieron a escribir, lo desmarcado, y olvida del registro a los clientes que no se eligieron: una carpeta compartida sigue mientras otro elegido la use);
   6. **los dos modelos Blink**, al final: sin ellos unicorn ya busca con el ranking léxico (`neural.rs` deja el grupo léxico) y la descarga es lo que más falla;
   7. `completed_at` en el registro: recién ahí la instalación cuenta como completa.
3. **Aplicar cambios** (administrador, `Apply`): solo `applySelection` (claves, `apis.toml`, skills, hooks y lo desmarcado). No detiene el daemon, no copia binarios, no toca PATH ni acceso directo y no revisa modelos: un cambio de agente o de clave no depende de la red ni de que unicorn esté en uso. Exige una instalación completa.

Al reemplazar desde otro ejecutable, el CLI recién copiado valida `unicorn.toml` y `apis.toml` con `settings --check ARCHIVO --compatible` o `apis --check ARCHIVO --compatible`. Un archivo válido conserva sus preferencias. Si su contenido resulta incompatible, se recrea ese archivo con los predeterminados vigentes. Un error de acceso o ejecución interrumpe la operación. El reemplazo conserva el almacén de claves. Si se restableció algún archivo, la ventana muestra su nombre antes de **Abrir administrador**.

Una instalación interrumpida muestra la causa, **Reintentar** (el mismo pedido: lo escrito y lo verificado no se repite) y **Volver al resumen**, que conserva las elecciones del asistente. Cerrar y volver a abrir cualquiera de los dos Manager vuelve al asistente para terminarla. En un reemplazo, **Reintentar la instalación** vuelve a ejecutarlo. La barra completa corresponde a un final exitoso. **Recargar datos** (Estadísticas y Memorias) y **Recargar lista** (Instalados › Programas) vuelven a consultar la sección.

4. **Usar:** el agente llama al hook ([hook.md](hook.md)) y corre `unicorn <comando>` ([cli.md](cli.md)).
5. **Desinstalar** (Configuración, con vista previa y confirmación): ver abajo.

## Reglas y excepciones

### Servicio (`service.go`)

- Una operación a la vez (`run` con `TryLock`; la segunda devuelve "hay otra operación en curso"). `Info`/`Warn`/`Progress` llegan como eventos `manager:log` y `manager:progress` (`eventui.go`, un evento por punto porcentual).
- Los errores salen en el idioma de la operación (`lang.text`), salvo los internos de `readTOML` y el detalle de `json_edit.go`.
- Los métodos `Memory*`, `SetLanguage`, `SetMemoryBudget`, `*Advanced*` y los `Sessions*` cortos, `LlamaList` y `LlamaRemove` no pasan por `run`; `SessionsEnable`, `SessionsRecalibrate` y `LlamaDownload` sí (descargan y calibran, con registro).
- **En la ventana:** `app.run` muestra la operación en un diálogo (`OperationModal`) o, en `SessionsEnable` y `SessionsRecalibrate`, dentro de la tarjeta que la lanzó (`app.run(…, place)` con la página; `OperationInline`: progreso, «Ver detalle» con el registro, «Listo» o el error), con la ventana usable y un punto de actividad en el menú lateral. Una segunda operación avisa y no arranca. Mientras corre una, la ventana no se cierra: el botón propio avisa y Go cancela `WindowClosing` (Alt+F4, barra de tareas) con `ManagerService.working`.
- **Cambios sin aplicar:** `app.agentsDirty` y `app.apiDirty` (lo marcado en cada sección distinto de lo aplicado; `draftDirty` es cualquiera de los dos) y el borrador de Avanzado (`app.guard`) forman `app.unsaved`. Agentes y Servicios API comparten un solo **Aplicar cambios** (`ApplyBar.svelte`), que guarda las dos secciones: cada página dice si la otra también cambió, el menú lateral marca con un punto las secciones con cambios y el botón queda deshabilitado sin cambios o con el almacén seguro sin responder. La ventana se lo pasa a Go con `SetUnsaved`; en `WindowClosing`, `closing()` cancela y emite `manager:close-requested`. Cerrar (cruz, Alt+F4, barra de tareas) con cambios abre `UnsavedDialog` (nombra las secciones con cambios): Cancelar, Descartar o Aplicar (cierra solo si salió bien). Salir de Avanzado con cambios sin guardar pregunta lo mismo (`app.requestPage`); en Agentes y API lo marcado se conserva entre páginas. Cada pantalla tiene un solo Aplicar o Guardar, arriba.

| Método | Qué hace |
|---|---|
| `State()` | `currentState` (`state.go`): instalado (completo), a medias (`partial`), versión, idioma, los 15 clientes (`hook`, `skill`, detectado, elegido y, si tienen perfiles, `profiles` con los encontrados y los elegidos: hoy Claude Code, Codex y MiniMax Code), proveedores con `configured` (nunca la clave; `keysError` si el almacén no respondió), la nota de cada cliente, PATH, acceso directo, rutas y tamaño de los modelos. Lo elegido sale del registro; sin instalación (o si una cortada no llegó a los agentes), de las carpetas del home (o Claude Code). |
| `Install`, `Apply`, `Reapply()` | Instalar (asistente), aplicar lo elegido (administrador) y reparar con lo aplicado. Devuelven `Result.next`: los próximos pasos por agente. |
| `UninstallPreview()`, `Uninstall()` | Lo que se borra, agrupado y con tamaño; `uninstall()` (la ventana ya confirmó, con "Cancelar" por defecto). |
| `VerifyModels()` | Comprueba el sha256 y descarga lo que falte. |
| `SetLanguage` | El idioma, desde Configuración; solo se escribe con instalación. |
| `SetUnsaved`, `Update`, `OpenInstalled` | Cambios sin aplicar para el cierre del sistema; actualizar desde otro ejecutable (arriba; `Result.reset` y `Result.next`). |
| `Stats()`, `Diagnostics()` | Lectura de `stats.json` y estado de la instalación. |
| `Memory*` | Pestaña Memorias, relaciones de archivos (abajo). |
| `Sessions*` | Pestaña Memorias, sesiones (abajo). |
| `LlamaList`, `LlamaDownload`, `LlamaRemove`, `SessionsRemoveModel` | Página Instalados (abajo). |
| `AdvancedSettings`, `SetAdvanced`, `ResetAdvanced` | Pestaña Avanzado (abajo). |

### Clientes, skill y hooks (`clients.go`, `profiles.go`, `skill.go`, `hooks.go`)

- **Tabla única:** cada fila de `clients` tiene la carpeta de skills, la variable que mueve su configuración (`COPILOT_HOME`, `GEMINI_CLI_HOME`, `QWEN_HOME`, `PI_CODING_AGENT_DIR`), su detector de perfiles (`profiles`, `nil` si no tiene; sumar uno es completar ese campo, y `ApplyRequest.profiles`, `Plan.Profiles` y la ventana lo toman por nombre de cliente), su hook (`hookSpec`) y el aviso para la persona (Codex `/hooks`, Copilot y Qoder reinicio, Pi reinicio o `/reload`).
- **Próximos pasos:** el aviso de cada cliente se ve en su tarjeta (marcada) y, al terminar Instalar, Aplicar, Reaplicar o Actualizar, en «Próximos pasos» (`NextSteps.svelte`) si su hook se escribió en esa operación. Un archivo que no se puede fusionar (JSONC, forma inesperada) no se toca y aparece ahí como paso manual con la ruta, el bloque y **Copiar**; con uno así, la pantalla final dice que falta un paso. Agregar un cliente es agregar una fila; `TestClientTargets` fija los destinos de los 15.
- **Skill:** `skills/unicorn/SKILL.md` tal cual, en **todos** los clientes con carpeta de skills (también los que tienen hook): su cuerpo es la guía de `session-start`. Codex, Zed, DAEX (antes ADE) y Pi comparten `~/.agents/skills`: se escribe una vez y el registro anota a cada cliente elegido. Devin Local usa `%APPDATA%\devin\skills` en Windows y `~/.config/devin/skills` en Linux y macOS. Pi recibe además su hook como extensión TypeScript (`hook.md`).
- **Perfiles:** Claude Code: `$CLAUDE_CONFIG_DIR` (o `~/.claude`) más todo `~/.claude*` con `.claude.json` (el de `~/.claude` es `~/.claude.json`); hooks en `<perfil>/settings.json` y skill en `<perfil>/skills`. Codex: `$CODEX_HOME` (o `~/.codex`) más todo `~/.codex*` con `config.toml`; hooks en `<perfil>/hooks.json`, skill en `~/.agents/skills`.
- **MiniMax Code:** la skill va en `<perfil>/skills`. La raíz principal sigue `MINIMAX_DATA_DIR`, luego `MAVIS_DATA_DIR` y finalmente `~/.minimax`. El Manager reconoce perfiles adicionales `~/.minimax-*` con `config.yaml`.
- **Detección** (`clientDetected`, siempre por la raíz efectiva): Claude Code, Codex y MiniMax Code por cualquiera de sus perfiles; los otros que comparten `~/.agents/skills`, por su carpeta propia (`detectDir`): DAEX por `~/.daex`, Pi por `~/.pi/agent` (o `PI_CODING_AGENT_DIR`) y Zed por su configuración (`%APPDATA%\Zed`, `~/.config/zed`). OpenCode requiere `~/.config/opencode`. Copilot, Gemini y Qwen comprueban la raíz efectiva que usarán al instalar.
- **Hooks:** qué evento y matcher escribe en cada cliente, y el formato del grupo: [hook.md](hook.md).
- **Fusión mínima** (`json_edit.go`): edita por posición sin reformatear lo demás, con `.bak-unicorn` antes. JSONC o estructura inesperada: no se toca y se muestra la entrada para agregar a mano.

### Claves (`keys.go`, `providers.go`)

- Solo en el almacén seguro (`go-keyring`, servicio `unicorn`) bajo el id por defecto de cada proveedor (`UNICORN_KEY_BRAVE_ANSWERS`, `_GEMINI`, `_PERPLEXITY`, `_OPENAI`, `_GROK`, `_BRAVE`, `_TAVILY`, `_EXA`, `_PERPLEXITY_SEARCH`). El registro guarda solo el id.
- La clave viaja una vez en `ApplyRequest` y en Go es `sensitive`; `State()` y los eventos nunca la tienen (`TestApplyKeepsKeysInTheStoreOnly`). El registro no anota claves: se consultan siempre en el almacén.
- **Borrar solo lo pedido:** `ApplyRequest.remove` son los proveedores configurados que la persona desmarcó; solo sus claves se borran. Un proveedor que falta del pedido conserva la suya. `readKey` distingue «no hay» de «no respondió»: con una instalación completa, un almacén que no responde frena Instalar/Aplicar/Reaplicar/Actualizar y `State.keysError` lo muestra en Agentes y Servicios API con **Reintentar** (`TestAnUnreadableStoreNeverDeletesKeys`).
- Una clave vacía o compuesta por espacios conserva la existente al cambiar el modelo o la URL. Para agregar o reemplazar una credencial, se ingresa un valor o se elige explícitamente reutilizar la de un servicio de la misma cuenta. Cancelar conserva el borrador previo.
- Guardar en el diálogo deja el cambio pendiente hasta **Aplicar cambios** o **Instalar**. Revisar modelos, cambiar de sección o reaplicar la instalación conserva el borrador. Si falla la escritura en el almacén, la ventana conserva la clave pendiente e informa cómo reintentar. Quitar un proveedor y aplicar elimina su clave.


### Prioridad de las API

En el asistente y en la pantalla API, las activas aparecen primero en cada grupo. El asa a la izquierda del logo permite arrastrarlas o moverlas con las flechas arriba y abajo. Aplicar guarda el orden de los dos grupos en `apis.toml`. Una tarjeta en pausa sigue activa y muestra el motivo y la fecha y hora local de vencimiento. En Avanzado → Web se ajustan los minutos de pausa (20 por defecto).

### Modelo y URL (`apis.go`, `components/ProviderRows.svelte`)

- La ventana Añadir/Editar de cada proveedor suma, debajo de la clave, un selector: **Modelo** (API inteligentes: Recomendado con su nombre, la alternativa si la hay, Personalizado) o **Conexión** (motores de pago y Brave Answers: Oficial o Personalizada). Personalizado pide modelo y/o URL base y avisa que la clave viaja a esa URL. **Restablecer**, siempre visible, borra la entrada en el acto (`ResetApis([nombre])`).
- `State()` corre `unicorn apis` (`readApis`): recomendado, alternativa, modelo y URL guardados y el problema de cada entrada; `apisError` si el archivo no se lee. Antes de instalar no hay binario: el selector no aparece y la ventana pide solo la clave.
- Una entrada inválida marca la fila con **Revisar** y muestra el motivo de Rust en la ventana. Con el archivo ilegible, un aviso arriba de las tarjetas ofrece **Restablecer** (con confirmación, `ResetApis()` borra `apis.toml`) y los selectores se ocultan.
- Al aplicar, `writeApis` reescribe la sección de cada proveedor (lo recomendado no se escribe; un proveedor quitado pierde la suya; las secciones ajenas quedan), valida con `unicorn apis --check` sobre `apis.toml.check` y renombra; sin secciones, borra el archivo. Con el archivo ilegible no lo toca y avisa, sin frenar la instalación. `Reapply` conserva el modelo y la URL guardados.

### Registro y desinstalación (`registry.go`, `uninstall.go`)

- `installations.json`: `completed_at` (cuándo terminó la última instalación completa; `null` si quedó a medias) e `items` con `client`, `kind` (`skill`, `hook`, `shortcut`), `file` e `installed_at`; la clave es cliente y archivo (una skill compartida tiene una entrada por cliente). Al leer se descarta lo que ya no tiene unicorn.
- **Detección** (`detect`): el registro más un escaneo de skills y hooks en **todos** los perfiles.
- **Vista previa** (`UninstallPreview`): integraciones, claves del almacén (o el error de lectura), entrada del PATH, tarea programada, procesos en curso y los datos de `<home>` agrupados con su tamaño (notas de sesiones, memoria de archivos, Blink, Gemma, `llama-server` propios, el resto). El diálogo de Configuración la muestra antes de confirmar.
- **Desinstalar** quita skills, grupos de hooks, acceso directo, todas las claves de Unicorn (aunque el almacén no se haya podido leer), la entrada del PATH, la tarea programada, termina la exploración y la corrida de sesiones en curso con lo que lanzaron (sus PID salen de `unicorn memory status` y `sessions-status`; `killTree` alcanza al `llama-server`), detiene el daemon y borra `~/.unicorn` (con `llama/`, el modelo y `sessions.db`; un `llama-server` que ya estaba en el equipo no se toca), también si solo quedó la carpeta. Si algo falla sigue con lo demás y lo informa. En Windows, si corre la copia, programa el borrado de la carpeta con un `cmd` desacoplado (`selfremove_windows.go`) y la ventana pide cerrarse.

### Memorias (`memory.go`, `views/Memory.svelte`)

- Subpestañas Relaciones de archivos y Sesiones. Todo pasa por `unicorn memory …` (JSON).
- **Explorar** lanza `unicorn memory explore` desprendido (`startDetached`: en Windows sin ventana, grupo propio, prioridad baja y fuera del job si se puede, y si el job no lo deja, adentro; en Unix `setsid` y prioridad 10) y lee el avance cada segundo; cerrar el Manager no la corta. **Cancelar** termina el proceso con lo que lanzó (`killTree`: en Windows `taskkill /T /F`; en Unix su grupo de procesos, que encabeza por `setsid`, systemd o launchd). Así una corrida de sesiones cancelada no deja su `llama-server` vivo (`TestKillTreeEndsTheChildren`, con procesos reales).
- Memorias es para ver y actuar: métricas, explorar o procesar, vaciar y la lista de proyectos con sus temas. Los topes y el intervalo se muestran en texto con un enlace «Ajustar en Avanzado» (`app.requestPage('advanced', 'memory')`).
- Tope entre 300 y 1024 MB en `[memory] relations_mb` (clave del catálogo, se ajusta en Avanzado › Memoria). Vaciar, Excluir/Incluir, Borrar por proyecto y **Controlar** (por ruta, páginas de 25, borrar un archivo o una relación) se bloquean durante una exploración. Detalle en [memoria.md](memoria.md).
- En las dos subpestañas, la lista de proyectos tiene un filtro en vivo en el cliente (`lib/filter.ts`): no distingue mayúsculas ni tildes, `\` vale como `/`, y cada palabra se busca en cualquier orden, tal cual o como letras en orden (`uncrn` → `unicorn`). **Controlar** (archivos) y **Ver** (temas de sesiones) abren un popup `Modal size="large"`; un tema o un «¿Borrar…?» se abren encima.

### Memoria de sesiones (`sessions.go`, `sessions_topics.go`, `llama.go`, `schedule.go`, `views/Sessions.svelte`)

- **Activar** (`SessionsPlan`, `SessionsEnable`): `findServers` busca `llama-server` en `<home>/llama/*/`, el PATH, los enlaces de winget y Homebrew, y lee su build con `--version` (más viejo que el catálogo: se marca). Si no se elige uno, se baja la build del catálogo embebido `llama.json` (releases de `ggml-org/llama.cpp`, versión fija, tamaño y sha256): Vulkan si existe el cargador del sistema (`vulkan-1.dll`, `libvulkan.so.1`), si no CPU; en macOS con Apple Silicon, Metal. Se extrae a `<home>/llama/<vulkan|cpu|metal>/` sin la carpeta raíz del paquete, rechazando rutas fuera de la carpeta. El modelo (Gemma 4 E4B Q5_K_M, revisión fija de Hugging Face) va a `<home>/models/gemma-4-e4b/` con el mismo `fetchVerified` que los Blink. La ventana muestra los tamaños y pide confirmación antes.
- **Calibrar:** `unicorn memory sessions-calibrate --server --model` (`calibrate.rs`, hasta una hora): prueba `-ngl 99 -ub 256|128|64 -fa off` y CPU con una entrada del tamaño de un bloque y elige la más rápida que termina. Si después `llama-server` se cae en una corrida, la corrida misma baja un escalón y lo deja en `[sessions] args` ([memoria.md](memoria.md#memoria-de-sesiones)). Los flags elegidos van a `[sessions] args`; la calibración y el intervalo, a `memory/sessions-setup.json` (para «Volver a lo calibrado»).
- **`[sessions]`** en `unicorn.toml`: `enabled`, `server`, `model` (rutas absolutas), `args`, `budget_mb` (300–3072) y `while_away`. Avanzado › Memoria cambia:
  - el intervalo (`SessionsSetInterval`);
  - `budget_mb` (`SessionsSetBudget`);
  - «Seguir procesando cuando no uso la PC» (`SessionsSetWhileAway`; activada por defecto; ver [memoria.md](memoria.md#corrida-unicorn-memory-sessions-la-lanza-la-tarea-programada)). **Avanzado › Memoria › llama-server** (`views/LlamaArgs.svelte`) edita los flags (texto separado por espacios), vuelve a lo calibrado o calibra de nuevo; el `llama-server` se cambia desde Instalados.
- **Pantalla:** sin activar, una tarjeta en 3 pasos (Motor, Modelo, Frecuencia) con la opción recomendada marcada y por qué. Activa: franja de estado (`SessionsStatus.engine`: build, aceleración, ruta y origen del `llama-server` en uso; **Cambiar** lleva a Instalados › Programas; **Desactivar**), métricas, Procesar, Espacio, y proyectos con sus temas en un popup.
- **Corregir un tema** (`components/SessionsTopic.svelte`, `SessionsRenameTopic`, `SessionsEditNote`): en el popup de un tema, un lápiz al lado del título y otro al lado de la «x» de cada nota ponen en edición el título o las líneas vigentes, en su lugar y con el mismo aspecto (`components/InlineEdit.svelte`, `.inline-edit` en `app.css`); ✓ guarda y ↶ cancela, Enter y Esc también. Fechas, fuentes, tags y líneas reemplazadas no se editan, y no se agregan líneas; las reglas son del núcleo ([memoria.md](memoria.md#base-memorysessionsdb-storers)). Una edición a la vez: con una abierta, un cambio esperando o una corrida, los demás lápices y todo borrado de la pestaña quedan desactivados.
- **Guardado diferido** (`lib/pending.svelte.ts`, `app.pending`): el cambio se ve enseguida con el aviso «Cambio guardado · Deshacer» (`app.say` con acción) y se escribe a los 5 s; Deshacer lo descarta sin escribir. Si falla, la vista vuelve atrás y avisa. Vive en la app, no en el popup: cerrar el popup o cambiar de página no lo cancela, y cerrar la app lo guarda ya (`app.close` hace `pending.flush`, que también espera un guardado en curso; mientras espera cuenta como `unsaved`, así Alt+F4 también pasa por ahí). Si ese guardado falla, la app no se cierra y el aviso de error queda a la vista. El título va como `--title=…`, así uno que empieza con «-» no se confunde con una opción.
- **Tarea programada** cada 5, 15 (por defecto), 30 o 60 min, con la sesión del usuario abierta (sigue después de reiniciar, sin abrir el Manager): Windows `schtasks /Create /XML` (`windowsTask`: corre `unicorn-manager.exe --sessions`, aplicación de ventana que lanza `unicorn memory sessions` sin consola y termina; una instancia, prioridad baja, recupera la corrida perdida con el equipo apagado y **corre con batería**: los valores por defecto de `schtasks /SC MINUTE` no la lanzaban sin cargador. Su límite de ejecución es de 3 h, una red de seguridad mayor que la corrida más larga: 30 min de tanda base más hasta 2 h con la PC inactiva y el bloque en curso. Si la cortara antes, se perdería el bloque a medias); Linux `unicorn-sessions.service` y `.timer` de systemd de usuario (5 min después de iniciar y cada N); macOS `dev.unicorn.sessions.plist` en `~/Library/LaunchAgents` (`RunAtLoad` y cada N). En los tres, si conviene trabajar lo decide la corrida: nada nuevo, batería por debajo del 30 % sin cargador o RAM libre menor que el modelo más 1 GB terminan enseguida sin levantar `llama-server`. Desactivar la quita; lo guardado queda.
- **Desactivación sola:** si `SessionsStatus` ve `enabled` con `missing` (falta el servidor o el modelo), escribe `enabled = false`, quita la tarea y avisa; los datos quedan y activar de nuevo vuelve a descargar.
- **Explorar:** proyectos → temas (búsqueda por título o tag, páginas de 25) → tema con sus notas (fecha, agente, sesión, líneas reemplazadas tachadas, fragmentos sin respaldo); borrar nota, tema, proyecto o todo; excluir; procesar ahora y cancelar.

### Instalados (`llama_inventory.go`, `views/Installed.svelte`)

- **Modelos:** los dos Blink («Requerido»: se revisan con `VerifyModels`, no se borran) y Gemma 4 E4B (ruta, tamaño y si está descargado, de `SessionsPlan.model`). **Borrar Gemma** (`SessionsRemoveModel`) escribe `enabled = false`, quita `model` de `[sessions]` y la tarea, y borra `<home>/models/gemma-4-e4b/`; las notas quedan. Si falta, la tarjeta lleva a activar la memoria (la descarga es de `SessionsEnable`).
- **Programas:** `LlamaList` devuelve los `llama-server` de `findServers` con `accel` (en los propios, el nombre de la carpeta; en los externos, vacío: no se lanza el servidor para saberlo) y `origin` (`unicorn`, `path`, `winget`, `homebrew`; `custom` si `[sessions] server` no está entre los encontrados), cuál está en uso y las builds del catálogo para el sistema (recomendada por `pick`, instalada o no). **Usar este** (solo con la memoria activa) llama a `SessionsSetServer` y calibra de nuevo. **Descargar** (`LlamaDownload(accel)`) usa `installBuild`; una aceleración fuera del catálogo da error. **Borrar** (`LlamaRemove`) solo acepta un archivo dentro de `<home>/llama/<accel>/` y borra esa carpeta entera; si contiene el `llama-server` en uso, primero desactiva la memoria y quita `server` de `[sessions]`. Un `llama-server` externo nunca se borra.
- La build de cada `llama-server` se recuerda por ruta, fecha y tamaño (`cachedBuild`): el estado se pide cada 3 s durante una corrida.

### Ventana (`App.svelte`, `components/TitleBar.svelte`, `components/Modal.svelte`)

- `.main` es una grilla de dos filas: la barra de título (panel fijo, a todo el ancho) y `.scroll`, lo único que se desplaza; la barra de scroll empieza debajo de la barra. Los botones de ventana van contra el borde derecho y «Unicorn › sección» a 14px del izquierdo. El contenido (`.inner`, máx. 1200px más `--gutter`) va centrado. Se arrastra (`--wails-draggable`) y el doble clic maximiza.
- `Modal`: cruz, `Esc` y clic en el fondo cierran (solo el diálogo de arriba). Tamaños `normal`, `wide` y `large` (`min(80vw, 1100px)` fijo, alto hasta 80vh); encabezado y pie quedan fijos y solo el cuerpo scrollea. `closable={false}` oculta la cruz (operación en curso). El snippet `tools` va en el encabezado, entre el título y la cruz: ahí van los buscadores compactos de Controlar y Temas, que no scrollean con la lista. El subtítulo (la ruta del proyecto) ocupa una línea con «…» y la ruta completa en el `title`.

### Resumen y Estadísticas

- Resumen: métricas, **Uso** (% de tokens ahorrados frente a lo que habría recibido el agente, consultas, tiempo medio y caché; solo si hay `stats.json`), **Estado de instalación** (CLI, Blink, memoria de sesiones con el motor en uso, búsqueda web) y accesos rápidos. No se muestran funciones que no existen.
- Estadísticas (`views/Stats.svelte`): **Recargar datos** junto al título y, debajo, el proyecto a mostrar en su propia fila a todo el ancho (`components/ProjectPicker.svelte`), así una ruta larga no saca nada de la pantalla. Se escribe en el mismo campo para filtrar con el filtro aproximado de Memorias (`lib/filter.ts`; `rank` pone primero lo que contiene lo escrito tal cual); «Todos los proyectos» es el valor por defecto y queda siempre primero. Cada opción muestra la carpeta y la ruta completa cortada con «…». Teclado: flechas, Enter, Esc. Un clic en una fila de la tabla «Por proyecto» también lo cambia.

### Avanzado (`advanced.go`, `views/Advanced.svelte`)

- Pestañas **Búsqueda y lectura**, **Web** y **Memoria** (por `tab` del catálogo), con grupos por `group` y la advertencia fija arriba: modificar solo si se sabe qué hacen. La vista junta en un grupo las claves seguidas, así que el orden de `config::BOUNDS` es el de la pantalla y cada grupo va en un solo bloque (lo controla un test). Búsqueda y lectura: Salida, Anexos, Prioridad por tipo de archivo, Exclusiones, Búsquedas sin resultado, Motor semántico y Ejecución. Cada fila: nombre en lenguaje común y una línea de qué afecta (textos es/en por clave en la vista); el nombre técnico, el rango y el valor por defecto en el `title` del nombre, y la clave al pasar el mouse. Pesos y «desde cuándo se achica un comando propio» con deslizador, bytes en KB, exclusiones una por línea. Los cambios quedan en borrador hasta **Guardar** (arriba, junto al título, con «Descartar cambios»); restablecer por fila o todo (con confirmación).
- **Memoria** tiene tres secciones separadas:
  - **Memoria de archivos:** archivos sugeridos (`output.often_used_max`), tope (`memory.relations_mb`) y memoria corta (`memory.recent_secs`, cuánto se recuerda lo entregado a cada agente).
  - **Memoria de sesiones:** intervalo y tope (fuera del catálogo: el intervalo reprograma la tarea; entran al mismo borrador y Guardar llama a `SessionsSetInterval` y `SessionsSetBudget`), más `recall.topics` y `recall.tokens`.
  - **llama-server** (`LlamaArgs.svelte`): los flags de `[sessions] args` con su propio Guardar, «Volver a lo calibrado» y «Calibrar de nuevo» (`SessionsSetArgs`, `SessionsResetArgs`, `SessionsRecalibrate`).
  
  Con `SessionsStatus.enabled` falso, las dos de sesiones se ven atenuadas y no se editan, con un enlace a Memorias › Sesiones. Guardar guarda cada parte por su lado: si una falla, lo demás queda y se avisa el error. «Restablecer todo» solo toca las claves del catálogo.

- `AdvancedSettings` corre `unicorn settings`: el catálogo de Rust (`config::catalog`) con clave, pestaña, grupo, unidad, tipo (`int`, `float`, `globs`), rango, paso, valor por defecto y valor del `unicorn.toml` del usuario. El Manager no repite rangos ni pasos: el campo numérico avanza de a `step` (en KB para los bytes).
- `SetAdvanced` (`sección.clave` → valor) y `ResetAdvanced` (claves; vacío = todas) solo tocan claves del catálogo. Escriben el archivo entero en `unicorn.toml.check`, lo validan con `unicorn settings --check` y recién entonces lo renombran: lo que Rust rechaza no llega al archivo y su mensaje vuelve a la ventana. Un entero llega de la ventana como `float64` y se escribe como entero.

### Estadísticas, diagnóstico y modelos

- `stats.go` lee `stats.json` **sin escribirlo** (`v: 2`): totales y por proyecto.
  - Cifras: consultas, búsquedas, tiempo medio, histograma de 16 rangos, % de caché e indexaciones.
  - Tokens: entregados al responder (sin el hook); crudo, ahorrados y % de todos los tipos; y `kinds`, una fila por tipo con llamadas, en el orden de `statsKinds`.
  - `statsUsage` es la única cuenta de ahorro en Go; los porcentajes se calculan ahí (`finish`), no en las vistas.
  - Sin archivo → `reason: missing`; otra versión o JSON inválido → `reason: format`.
  - No hay datos por día ni por agente.
- Estadísticas (`views/Stats.svelte`): un selector **Todos | proyecto** en la cabecera, o un clic en la fila del proyecto, elige qué cifras mostrar (el total y cada proyecto traen lo mismo). Muestra la tabla **Por tipo** (llamadas, sin Unicorn, entregados, ahorrados, %) y **Por proyecto**.
- `diagnostics.go`: `unicorn --version` (tope de 5 s), si existen binario, Manager, `unicorn.toml`, `stats.json` y los dos accesos directos, PATH, y por modelo si están sus archivos con el tamaño del catálogo (el sha256 lo comprueba `VerifyModels`). Si el GGUF de `[sessions] model` está en disco, suma esa entrada con `sessions: true`; «Revisar modelos» no la toca (su descarga y su sha256 son de `sessions.go`) e Instalados muestra Gemma desde `SessionsPlan`. El estado del daemon no se informa.
- Catálogo embebido `models.json`: `blink-code-16M` (~63 MB) y `blink-multilingual-64M` (~255 MB; MB de 1.048.576 bytes, como en la pantalla), revisión fija de Hugging Face, tamaño y sha256 por archivo. Se descarga a `<archivo>.part` y se renombra solo si el sha256 coincide; lo correcto se reutiliza.

### PATH y acceso directo (`path*.go`, `shortcut*.go`)

- PATH: `HKCU\Environment\Path` en Windows (conserva `REG_EXPAND_SZ` y avisa a las ventanas abiertas); una línea con `# unicorn` en el rc del shell en Unix (zsh, bash, fish o `.profile`).
- Acceso directo, siempre en dos lugares (los dos quedan en el registro y la desinstalación los borra): el menú del sistema y el Escritorio. Windows: `Unicorn Manager.lnk` en el Menú Inicio y en el Escritorio real (`KnownFolderPath(FOLDERID_Desktop)`, respeta la redirección a OneDrive), con COM `WScript.Shell` vía `go-ole` en un hilo propio. Linux: `unicorn-manager.desktop` (ejecutable) en `$XDG_DATA_HOME/applications` y en `XDG_DESKTOP_DIR` (`user-dirs.dirs`, si no `~/Desktop`; `xdgDesktopDir`). macOS: un `.app` mínimo en `~/Applications` y otro en `~/Desktop`.

## Compilación

`unicorn_build.ps1` (Windows PowerShell 5.1 o pwsh 7; CI lo usa en los tres sistemas) y `unicorn_build.sh` (bash 3.2+, Linux y macOS), en la raíz, con las mismas flags (`--help`): avisan qué herramienta falta (cargo; sin `--core`, go y npm) antes de empezar, compilan unicorn release a `out/`, copian `unicorn[.exe]` y `skills/unicorn/SKILL.md` a `installer/payload/`, corren `npm ci` (solo si cambió el lock) y `npm run build` en `frontend/` (el binario embebe `frontend/dist`) y `go build` → `out/unicorn-manager[.exe]` (`-H windowsgui` en Windows). `--core` compila solo unicorn; `--test` corre antes las verificaciones de Rust (y, sin `--core`, `svelte-check`, `gofmt`, `go vet` y `go test`) y no compila si fallan; `--clean` borra `out/`, `target/release` y lo intermedio antes y lo intermedio después; `--purge` corre `cargo clean` al terminar (sin él, avisan si `target/` pasa de 10 GB); `--bench` corre `unicorn admin eval` sobre `tests/fixtures` con `UNICORN_STATS=0`; `--package` arma el paquete de release (lo usa CI). Diagnóstico, solo para probar: `--debug` (= `--dev-log`, registro en `~/.unicorn/logs/dev.jsonl`) y `--dev-pace` (memoria de sesiones a ritmo de prueba) compilan el núcleo con esas features (sin `--core`, el Manager lo embebe), `--test` corre clippy y los tests sin y con ellas, y ninguna se combina con `--package` ([benchmarks.md](benchmarks.md#features-de-compilación-para-medir)). La versión que se graba en el Manager (`-X main.version`) es la de `Cargo.toml` (`vX.Y.Z`) salvo que `--version` diga otra compatible; la barra de título la muestra en su propia burbuja, junto a «Solo local» (sin los scripts, `dev`).

- No hace falta `wails3` para compilar: los bindings TS están versionados en `frontend/bindings/`. Se regeneran con `wails3 generate bindings -clean -ts -i -d frontend/bindings` (desde `installer/`) cuando cambia `ManagerService` o sus tipos.
- Logo: `assets/unicorn.logo.png` (cuadrado, de 256 px o más) es la única fuente. En Windows, los scripts generan en cada compilación `rsrc_windows_{amd64,arm64}.syso` con `go run ./cmd/syso` (ícono del `.exe`, más el manifiesto y la versión de `build/windows/`); sin los scripts, `go build` da un `.exe` sin ícono. Los scripts copian además el logo a `payload/unicorn.png` (ícono del `.desktop` de Linux), y la interfaz lo importa de `assets/` (`Logo.svelte`). En Linux, cgo con `libgtk-4-dev` y `libwebkitgtk-6.0-dev`.
- No se versionan `out/`, `payload/` (salvo su `README.md`), los `.syso`, `frontend/dist/` ni `frontend/node_modules/`. Para la interfaz: `wails3 dev`.

## Dónde está el código

| Archivo | Qué |
|---|---|
| `service.go`, `state.go`, `eventui.go` | lo que llama la ventana, la foto de `State` y los eventos |
| `plan.go`, `install.go`, `uninstall.go` | validación del pedido, instalación y desinstalación |
| `clients.go`, `profiles.go`, `providers.go`, `models.go` (`models.json`) | catálogos: clientes (y sus perfiles detectados), API y modelos |
| `binary.go`, `skill.go`, `hooks.go`, `json_edit.go`, `keys.go`, `unicorn_toml.go` (`writeChecked`), `registry.go` | lo que se escribe en el equipo |
| `memory.go`, `sessions.go`, `sessions_topics.go`, `stats.go`, `diagnostics.go` | pestañas que leen de Unicorn |
| `llama_inventory.go` | inventario, descarga y borrado de `llama-server` (página Instalados); el modelo se borra con `SessionsRemoveModel` (`sessions.go`) |
| `llama.go` (`llama.json`), `archive.go`, `schedule.go` | `llama-server` y modelo de la memoria de sesiones, extracción de .zip/.tar.gz, tarea programada |
| `environment.go` (`env.cli` corre `unicorn`), `fsutil.go` (escritura atómica, JSON, respaldo `.bak-unicorn`), `path*.go`, `shortcut*.go`, `proc_*.go`, `selfremove_*.go`, `locale_*.go`, `lang.go` | entorno inyectable y diferencias por sistema |
| `cmd/syso` | genera los `.syso` de Windows desde el logo (lo corren los scripts) |

**Tests:** `environment` inyecta `home`, `userHome`, `getenv`, `payload`, `path`, `models`, `stopEngine`, `self`, `shortcutDir`, `desktopDir`, `launch`, `version`, `memory` (con `long` para la calibración), `llama` (sistema, catálogo y hosts de descarga) y `schedule` (los comandos del sistema se anotan), así que no tocan el entorno real ni la red; el almacén es `keyring.MockInit()`. En Windows crean un `.lnk` real en una carpeta temporal. `UNICORN_HOME` es solo para tests.

## Sin verificar

- Los recorridos del spec archivado `2612072000-manager-aplicar-y-recuperar` en la ventana real: aplicar con `unicorn.exe` en uso y sin red, almacén caído y recuperado, instalación cortada en la descarga y reabierta desde los dos Manager, próximos pasos de Codex/Qoder/Copilot y de un JSONC, desinstalar con una exploración corriendo, avisos por sección.
- Si la corrida de sesiones muere por otra vía (el Administrador de tareas, un corte), su `llama-server` queda vivo hasta que alguien lo cierre: el Manager solo cubre Cancelar y Desinstalar.
- `killTree` en Linux y macOS con una corrida lanzada por la tarea programada real (systemd, launchd).

- La ventana real en Windows: instalar con teclado, modificar desde la copia, acceso directo y desinstalar con autoborrado (la interfaz se revisó en un navegador con un servicio simulado).
- Linux y macOS en una máquina real (incluido el `.app`).
- `unicorn.exe` bloqueado por un cliente abierto; instalar encima con el daemon vivo en Windows.
- Los hooks en cada cliente real.
- La pantalla Avanzado en la ventana real (guardar, restablecer, error de rango, pestaña Memoria con la memoria de sesiones activa y apagada), el aviso de la memoria de sesiones con la ventana usable, el cierre bloqueado (botón, Alt+F4 y barra de tareas), la página Instalados (usar, bajar y borrar un `llama-server`, borrar Gemma), la franja de estado de Sesiones y la tarjeta Uso del Resumen: se revisa con el próximo release.- La memoria de sesiones desde la ventana en Linux y macOS (en Windows, descarga, calibración y tarea programada probadas al reinstalar el 2026-12-05).
- CUDA y MLX (`mlx-lm`) están descartados por ahora: Vulkan cubre NVIDIA, AMD e Intel, CUDA pesa 230–600 MB más y macOS usa Metal.
