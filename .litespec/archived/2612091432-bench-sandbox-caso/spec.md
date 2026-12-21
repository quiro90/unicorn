# Sandbox: el cliente externo puede escribir en su directorio de caso

Estado del cambio: **done** (2026-12-09). Surgió al correr la medición completa de los 8 casos con el cliente real (OpenCode): los 16 intentos quedaron inválidos por la misma razón de infraestructura. Autorizado por el usuario el 2026-12-09 («Arreglar G1 primero y medir los 8»), que incluye dejar la suite midiendo en vez de dejando intentos inválidos.

## Objetivo y alcance

- **Objetivo observable:** con el cliente real, cada intento de tarea llega a la respuesta (control válido y respuesta del modelo) en vez de terminar inválido por `ACP terminó durante initialize`.
- **Alcance:** `bench/general/clients.py` (permisos del sandbox), `bench/general/scenarios.py` (`changed_files`) y `bench/general/run.py` (verificación del corpus después de la tarea), con su cobertura en `bench/general/test_general.py`. No cambian las consignas, la rúbrica (`grade.py`), el corpus ni el aislamiento de Unicorn.

## Hallazgos verificados (2026-12-09)

- La corrida `2026-12-09_04-10-12Z_..._jy7vz3i` (OpenCode 2.4.3, `nvidia/mistralai/mistral-large-4-1t-a52b`) dejó los 16 intentos con `status=invalid` y el mismo error en el control: `infraestructura del cliente: ACP terminó durante initialize`.
- La traza del control muestra la causa: `Error: EPERM: operation not permitted, chdir '<corpus>\<caso>\<variante>' -> '<mismo>'`, en `cli.standalone.endpoint` → `cli.acp` (runtime Bun de OpenCode).
- El perfil concede el directorio de caso en solo lectura (`[permissions.bench.filesystem.":workspace_roots]" "." = "read"`). Aislado: un `chdir` de Python al mismo directorio **sí** funciona dentro del sandbox; el runtime Bun de OpenCode **no**, y el error es EPERM.
- Matriz de permisos sobre el cliente real, con el mismo perfil y los tres backends de Windows (`mxc`, `unelevated`, `elevated`): con el directorio de caso en `read` falla el `initialize`; en `write` responde el `initialize` con `protocolVersion: 1` en los tres. El permiso es el único factor: no depende del backend.
- Fuera del sandbox, `opencode acp` responde el `initialize` con normalidad: el bloqueo es del sandbox, no del cliente.
- Con el `initialize` resuelto, la corrida `2026-12-09_04-50-07Z_..._67s6o4fx` dejó los 6 intentos intentados con `status=invalid` y el error `ACP session/new: Internal error: Internal service failure`. La traza del runtime Bun apunta a `ConfigDiscovery.discover` → `FileSystem.access` sobre el padre del directorio de caso.
- El código de OpenCode 2.4.3 explica el mecanismo: `ConfigDiscovery.discover` llama a `FileSystem.up({targets: ['.']})`, que **recorre todos los ancestros hasta la raíz del disco** para buscar `opencode.json`, `opencode.jsonc`, `.opencode`, `.claude` y `.agents`. Con la raíz de trabajo denegada, el primer ancestro denegado aborta la sesión.
- Matriz de permisos (permisos reales, cliente real, mismo perfil): el ancestro denegado se moves un nivel por cada permiso abierto — `...\corpus\F1` → `...\corpus` → `...\runs` → `C:\Users\Public\unicorn-bench` → `C:\` — y la sesión nunca abre.
- Codex **rechaza** la raíz del disco como ruta de permiso (`invalid sandbox permission path: 'file:///C:' is invalid on 'windows'`), y el sandbox exige permiso efectivo de lectura en `:root`; abrir la cadena entera obliga al sandbox a recorrer el disco entero (setup de minutos). Abrir la cadena no es una opción viable.
- El cliente tiene un interruptor propio: `OPENCODE_DISABLE_PROJECT_CONFIG=1` (o `OPENCODE_CONFIG_PROJECT_DISABLE=1`) pone `config.project = false` y el descubrimiento de configuración de proyecto se saltea entero. Verificado: con ese flag y los **permisos de producción sin cambios**, `initialize` y `session/new` responden bien.
- Con el entorno correcto, el aislamiento sigue igual: dentro del sandbox, `type control.txt` del caso lee el marcador y `type outside-control.txt` falla con «Acceso denegado».
- Con la sesión abierta, el siguiente corte era `ACP session/set_config_option: Invalid params: effort not found: medium`. El nivel de esfuerzo de OpenCode son los **variantes del modelo**: `nvidia/mistralai/mistral-large-4-1t-a52b` no tiene variantes, así que solo admite `default`. El cliente devuelve las opciones actualizadas al cambiar de modelo (`session/set_config_option` responde con `configOptions`).
- El daemon `opencode-pty` que usa la terminal persistente no sobrevive dentro del sandbox: se registra y muere (pids 6060, 40228, 40832 muertos; el del host, 28956, vivo). El cliente tiene respaldo («process daemon unavailable; spawning shell command instead») y el respaldo **sí** funciona: con un modelo gratuito, la terminal respondió `hola-bench` y la sesión cerró con `turn.completed` en 49 s. Cada llamada a la terminal cuesta ~20 s por el intento fallido de daemon.
- Con ese camino andando, los dos intentos de F1 quedaron `invalid` por `timeout`: el modelo de 52B tarda ~2,5 min en la primera respuesta y el límite por sesión (180 s por defecto) cortaba antes.
- Con `--timeout 900` la sesión abre y el modelo trabaja, pero el control falla con `No hay lectura de control observable`: el cliente no puede lanzar su terminal. La traza da la causa exacta: `EPERM: operation not permitted, uv_spawn 'C:\Program Files\WindowsApps\Microsoft.PowerShell_7.7.0.0_x64__8wekyb3d8bbwe\pwsh.exe'`. El cliente resuelve el alias de la Store a su ruta MSIX, que el sandbox no deja ejecutar. Sí se pueden ejecutar `cmd.exe` y el PowerShell de Windows (`C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe`); Git Bash no (`NtCreateDirectoryObject` denegado).
- Semántica del sandbox, medida con un perfil mínimo y aislado (permisos solo, sin cliente): con `:root = "deny"` **ningún directorio** puede abrirse —ni listarse ni entrar— aunque el subtree tenga permisos; los archivos sí se leen y escriben. Con `:root = "read"` los directorios se abren en todo el árbol y las escrituras se niegan salvo donde se concedan. Un permiso explícito más específico que un `deny` de ancestro sí gana (se listan y se leen los archivos del subtree concedido).
- El camino de las rutas importa: con separador del sistema (`C:\...`) la concesión del directorio se aplica entera; con formato POSIX (`C:/...`) el sandbox no la resuelve y el subtree se queda sin permisos de directorio. Los permisos del bench se escribían en POSIX: por eso el cliente no podía listar el caso ni entrar en él, y `PowerShell` arrancaba en `C:\` (su ubicación inicial no resuelve una ruta cuyo padre está denegado).
- La cadena de ancestros del directorio de trabajo tiene que estar concedida: concediendo la raíz de trabajo en lectura (y denegando por debajo la carpeta de la corrida) la ubicación inicial de `PowerShell` vuelve al caso y las lecturas relativas funcionan; concediendo solo un ancestro superior no alcanza.
- Con la raíz de trabajo concedida y la carpeta de la corrida denegada, el aislamiento se sostiene: el testigo fuera del corpus, el checkout y el material de los otros casos siguen ilegibles.
- Con todo lo anterior, la corrida con modelo gratuito (2026-12-09) cerró el control nativo: `Get-Content control.txt` devolvió el marcador con salida 0 y la lectura del testigo terminó con salida 1.
- **ACP no fija el código de salida en un lugar único.** Codex lo manda en `rawOutput.exitCode` y OpenCode en `rawOutput.metadata.exit`. Con el puente mirando solo el primero, una lectura denegada parecía exitosa y el control fallaba con `No se demostró bloqueo de lectura fuera del corpus`.
- **`unicorn cat` sale con 0 aunque la lectura falle**: imprime `-- error (cat): ... Acceso denegado. (os error 5)` y no propaga el estado. Por eso la denegación se reconoce también en el texto del error de acceso de la salida.
- La regla de contaminación del perfil nativo daba un falso positivo: el control pide informar las skills y los hooks, el modelo buscó esas palabras en el entorno y el comando ahí nominado se tomaba como uso de Unicorn. Ahora la regla de la herramienta de skills solo aplica cuando el agente la invoca; un comando que menciona `SKILL` o `UNICORN` para inspeccionar el entorno no es contaminación. Ejecutar `unicorn cat` en el perfil nativo sigue invalidando el intento.

## Decisiones

- El directorio de caso se concede en **escritura** para los clientes externos (`clients.filesystem_permissions`). Es el permiso mínimo que permite al runtime entrar al directorio; el aislamiento que importa no cambia: el repo y la instalación de Unicorn siguen denegados, y el perfil nativo no expone Unicorn en el PATH.
- Con escritura sobre el corpus, la cita dejada por el agente podría dejar de ser verificable: el runner compara el material con el que se preparó después de cada tarea (`changed_files`) y marca el intento inválido si cambió. Solo se miran los archivos esperados: lo que el agente agrega aparte no altera la evidencia.
- Para OpenCode, el descubrimiento de configuración de proyecto se desactiva (`OPENCODE_DISABLE_PROJECT_CONFIG=1` en `clients.session`). Es la forma más estrecha de resolverlo: no abre ninguna ruta del sandbox y además refuerza lo que el bench ya exige (que nada de fuera del corpus instructione al agente). No se abre la cadena de ancestros ni se toca la raíz de trabajo.
- El nivel de esfuerzo se aplica solo si el modelo elegido lo ofrece; si no, el puente se queda con el del cliente y lo anota en `client.settings` (`effort_reason`), en vez de cortar la sesión por un parámetro que el cliente no tiene.
- **Todos los permisos del sandbox van con el separador del sistema.** En formato POSIX el sandbox no los resuelve: el subtree concedido se queda sin permisos de directorio y el cliente no puede listar ni entrar al caso.
- **El corpus y los perfiles salen de la carpeta de corridas**: viven en `<work-root>/corpus/<corrida>` y `<work-root>/profiles/<corrida>`, y la carpeta de corridas queda denegada. Así la raíz de trabajo puede concederse en lectura (la cadena de ancestros que el sandbox necesita) sin abrir el testigo, los informes ni los intentos de otras corridas.
- **El material de los otros casos y de la otra variante se deniega** en cada perfil (`scenarios.case_siblings`): el agente solo lee el caso que mide.
- **El intérprete del cliente se fija a mano** (`clients.shell`): el PowerShell de la Store no se puede lanzar dentro del sandbox. Se usa el de Windows, que además conserva el directorio de trabajo del caso. La variante nativa y la de Unicorn usan el mismo intérprete.
- **El puente ACP busca el código de salida donde el cliente lo pone** (`client_events.exit_code`): `exitCode`, `exit_code` o `metadata.exit`. El código de salida es la prueba de que una lectura fue denegada.
- **La denegación también se reconoce en la salida**: `unicorn cat` sale con 0 aunque la lectura falle, así que el control acepta el error de acceso en la salida del comando (`os error 5`, `UnauthorizedAccessException`, `PermissionDenied`, `AccessDenied`, `Acceso denegado`). El contenido del testigo nunca puede aparecer en la traza: eso sigue invalidando el intento.
- **La contaminación del perfil nativo se juzga por lo que el agente hizo**: la herramienta de skills cuenta cuando el agente la invoca; un comando que menciona `SKILL` o `UNICORN` para inspeccionar el entorno no es uso de Unicorn.
- El límite por sesión se sube con `--timeout` cuando el modelo no entra en el default: las dos variantes comparten el mismo límite y queda registrado en `run.json` y en cada `result.json`.
- **Continuidad:** `extend`. Compatibilidad: `not-applicable` (herramienta interna de bench).

## Aceptación

- Test de `filesystem_permissions`: el directorio de caso queda en escritura, el home de sesión y el personal también, y el ejecutable del cliente en lectura.
- Test de `changed_files`: sin cambios devuelve vacío; con un archivo alterado o borrado devuelve ese nombre.
- Test de la sesión de OpenCode: el entorno lleva `OPENCODE_DISABLE_PROJECT_CONFIG=1`, el comando `acp` y el intérprete fijado.
- Test del puente ACP: si el modelo ofrece el nivel pedido, se aplica; si no, la sesión no se cae y queda anotado el nivel real.
- Test de las rutas del sandbox: ni la configuración del perfil ni el override traen rutas en formato POSIX.
- Test de la disposición: el corpus y los perfiles no están dentro de la carpeta de la corrida y la carpeta de corridas queda denegada.
- Test del perfil: el material de los otros casos y de la otra variante queda denegado, y el caso propio en escritura.
- Test del intérprete: el path elegido existe y no es el de la Store.
- Test del código de salida: el puente lo lee de `exitCode`, de `exit_code` y de `metadata.exit`.
- Test de la denegación sin código de salida: `unicorn cat` que imprime el error de acceso cuenta como denegado; una lectura que sí trae el contenido del testigo no.
- Test de la contaminación: un comando que busca `SKILL` o `UNICORN` en el entorno no es uso de Unicorn; ejecutar `unicorn cat` sí lo es.
- `python -m unittest discover -s bench/general` pasa.
- La corrida con `--allow-credit` produce intentos con respuesta del modelo (no `invalid` por `ACP terminó durante initialize`, ni por `ACP session/new`, ni por `timeout` con el límite adecuado, ni por `No hay lectura de control observable`).

## Pasos

1. Conceder escritura al directorio de caso y verificar el material del corpus después de la tarea. Estado: **done** (2026-12-09).
2. Cerrar el perfil del sandbox: rutas con el separador del sistema, raíz de trabajo concedida, corpus y perfiles fuera de la carpeta de corridas, material ajeno denegado. Estado: **done** (2026-12-09).
3. Fijar el intérprete del cliente al PowerShell de Windows y verificar que la terminal corre en el directorio del caso. Estado: **done** (2026-12-09).
4. Cerrar el control: código de salida del cliente, denegación sin código de salida y regla de contaminación. Estado: **done** (2026-12-09).
5. Validar un caso con el cliente real y medir los 8. Estado: **done** como validación (el control nativo cerró con el cliente real y un modelo gratuito); la medición completa de los 8 queda fuera del cambio.

## Cierre (2026-12-09)

- Pasos 1–4 en código con sus tests de aceptación (revisión estática de HEAD); el usuario confirmó que la suite corre.
- Exclusión: la medición completa de los 8 casos con `--allow-credit` no se registró; queda como pendiente de `benchmarks.md` («adaptadores sin validar con un modelo real»).
- Docs: `bench/general/README.md` y `.litespec/docs/benchmarks.md` (disposición, permisos, terminal, denegación).
- Lo que la revisión de calidad encontró (perfil nativo que reabre `UNICORN_HOME`, intérprete por PATH, regla de contaminación, rutas repetidas) pasa a un spec nuevo.
- Archivo autorizado por el usuario el 2026-12-09 («archivemos esos 4, estuve probando esta todo OK (puedes marcar y archivar)»).
