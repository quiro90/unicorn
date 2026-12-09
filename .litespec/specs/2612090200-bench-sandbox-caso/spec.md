# Sandbox: el cliente externo puede escribir en su directorio de caso

Estado del cambio: **implementing** (2026-12-09). Surgió al correr la medición completa de los 8 casos con el cliente real (OpenCode): los 16 intentos quedaron inválidos por la misma razón de infraestructura. Autorizado por el usuario el 2026-12-09 («Arreglar G1 primero y medir los 8»), que incluye dejar la suite midiendo en vez de dejando intentos inválidos.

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

## Decisiones

- El directorio de caso se concede en **escritura** para los clientes externos (`clients.filesystem_permissions`). Es el permiso mínimo que permite al runtime entrar al directorio; el aislamiento que importa no cambia: el repo y la instalación de Unicorn siguen denegados, y el perfil nativo no expone Unicorn en el PATH.
- Con escritura sobre el corpus, la cita dejada por el agente podría dejar de ser verificable: el runner compara el material con el que se preparó después de cada tarea (`changed_files`) y marca el intento inválido si cambió. Solo se miran los archivos esperados: lo que el agente agrega aparte no altera la evidencia.
- Para OpenCode, el descubrimiento de configuración de proyecto se desactiva (`OPENCODE_DISABLE_PROJECT_CONFIG=1` en `clients.session`). Es la forma más estrecha de resolverlo: no abre ninguna ruta del sandbox y además refuerza lo que el bench ya exige (que nada de fuera del corpus instructione al agente). No se abre la cadena de ancestros ni se toca la raíz de trabajo.
- El nivel de esfuerzo se aplica solo si el modelo elegido lo ofrece; si no, el puente se queda con el del cliente y lo anota en `client.settings` (`effort_reason`), en vez de cortar la sesión por un parámetro que el cliente no tiene.
- El límite por sesión se sube con `--timeout` cuando el modelo no entra en el default: las dos variantes comparten el mismo límite y queda registrado en `run.json` y en cada `result.json`.
- **Continuidad:** `extend`. Compatibilidad: `not-applicable` (herramienta interna de bench).

## Aceptación

- Test de `filesystem_permissions`: el directorio de caso queda en escritura, el home de sesión y el personal también, y el ejecutable del cliente en lectura.
- Test de `changed_files`: sin cambios devuelve vacío; con un archivo alterado o borrado devuelve ese nombre.
- Test de la sesión de OpenCode: el entorno lleva `OPENCODE_DISABLE_PROJECT_CONFIG=1` y el comando `acp`.
- Test del puente ACP: si el modelo ofrece el nivel pedido, se aplica; si no, la sesión no se cae y queda anotado el nivel real.
- `python -m unittest discover -s bench/general` pasa.
- La corrida con `--allow-credit` produce intentos con respuesta del modelo (no `invalid` por `ACP terminó durante initialize`, ni por `ACP session/new`, ni por `timeout` con el límite adecuado).

## Pasos

1. Conceder escritura al directorio de caso y verificar el material del corpus después de la tarea. Estado: **implementing** (2026-12-09).
