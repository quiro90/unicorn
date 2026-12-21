# Unicorn Desktop sin memoria de sesiones, web ni claves

Estado `done` · Explore confirmado el 20/12/2026 · Implementación autorizada el 20/12/2026 · Archivado el 20/12/2026

## Objetivo

Unicorn Desktop vuelve a ser solo rankeador y contextualizador local. Se borran por completo la memoria de sesiones (con llama-server, Gemma y Sesiones Cloud), la búsqueda y lectura web y todo pedido de claves. Queda la memoria de archivos, que pasa a llamarse **Relación de archivos**. El Manager queda con menos menús: salen Búsquedas Web e Instalados, y Avanzado se reorganiza.

**Por qué** (dicho por el usuario): la memoria y la web pasan a ser del servicio pago unicorn-cloud (MCP); ofrecer casi lo mismo gratis en Desktop compite con él. Leer los historiales de los agentes en segundo plano es invasivo. Así cada proyecto se ocupa de lo suyo y hay menos que mantener.

## Requisitos

**Memoria de sesiones y Sesiones Cloud**
- **R1.** No queda código de la memoria de sesiones en el núcleo: `crates/unicorn-core/src/memory/sessions/` se borra entero. `last_user_text`, que usa la reducción de salidas (`run/after/mod.rs::reduce`), se conserva fuera de `sessions` con el mismo comportamiento.
- **R2.** La CLI no tiene `unicorn recall`, ningún `unicorn memory sessions-*` ni `admin sessions-eval`. El hook ya no muestra la línea de inicio `-- session memory: …`. `unicorn stats` no muestra nada de sesiones.
- **R3.** La configuración no tiene `[sessions]`, `[sessions_cloud]` ni `[recall]`, ni sus claves en el catálogo de Avanzado.
- **R4.** El Manager no tiene memoria de sesiones, Sesiones Cloud, llama-server, Gemma, calibración, tarea programada ni recomendación de hardware para el modelo.

**Web y claves**
- **R5.** No hay búsqueda ni lectura web: salen `unicorn web` y `unicorn apis`, `run/web/` y `sources/` (con `sources.db`). `curl` e `Invoke-WebRequest` dejan de pasar por Unicorn y corren tal cual, como cualquier comando que no es de lectura.
- **R6.** El hook deja de reemplazar las herramientas web nativas de los agentes (`WebSearch`, `WebFetch`, `google_web_search`, `web_search`, `web_fetch`, `web_extract`): pasan sin cambios.
- **R7.** Unicorn Desktop no pide ni guarda ninguna clave: salen `apis.toml`, el almacén seguro en Rust (`keyring`, `keyring-core`) y en Go (`go-keyring`), y `ureq` si no le queda otro uso.
- **R8.** El Manager no tiene la página Búsquedas Web, el paso «Búsquedas Web» del asistente de instalación ni la sección web de Estadísticas.

**Manager reorganizado**
- **R9.** La barra lateral queda: Resumen, Agentes, Estadísticas, **Relación de archivos**, Configuración, Avanzado. Salen Búsquedas Web e Instalados, y los atajos Ctrl+N siguen el nuevo orden.
- **R10.** La página «Memorias» pasa a ser **Relación de archivos** / **File relations**, con solo el contenido de la actual pestaña «Relaciones de archivos» y sin pestañas internas.
- **R11.** Resumen no muestra memoria de sesiones, búsqueda web ni claves; los modelos que revisa son solo los Blink.
- **R12.** Avanzado tiene tres pestañas:
  - **Salida:** resultados con contenido, piso y techo de tokens, porcentajes (alta relevancia, baja relevancia, listados), «related» (espacio y definiciones), y límites de la herramienta (archivos que se ordenan, líneas que se analizan, tiempo de la herramienta).
  - **Archivos y búsqueda:** prioridad por archivo (pesos de tests, generados y documentación; ocultar lo que no tiene relación), exclusiones, búsqueda sin resultado (vacías y flojas antes de parar), motor semántico (candidatos, tiempo, modelos en memoria) y relación de archivos (archivos sugeridos, tope de espacio, memoria corta).
  - **Modelos:** lo que hoy muestra Instalados › Modelos para los Blink (estado, carpeta, integridad SHA-256) y el botón «Revisar modelos».
- **R13.** Avanzado no tiene la pestaña Web ni Memoria; no quedan opciones `web.*`, `recall.*`, `sessions_cloud.*`, de la memoria de sesiones ni de llama-server. El texto de memoria corta (`memory.recent_secs`) no menciona `unicorn recall`.
- **R14.** Configuración › Desinstalar: salen «Claves de Búsquedas Web», «Claves de memoria (Sesiones Cloud)», la tarea programada y llama-server. «Memoria» pasa a ser «Relación de archivos» y «Modelos» habla solo de Blink. Desinstalar trabaja sobre lo que existe en la versión nueva.
- **R15.** Restos de versiones anteriores: el Manager no los borra ni los migra al instalar o actualizar; se ignoran. Al desinstalar, si detecta restos (ver Decisiones), ofrece una casilla aparte, **desmarcada**, para borrarlos; solo se borran si el usuario la marca.
- **R16.** Configuración vieja: sin migración ni código de compatibilidad. Un `unicorn.toml` que el CLI nuevo no acepta se restablece con el mecanismo que ya existe (`resetIncompatible`), ahora solo para `unicorn.toml`.

**Textos y documentación**
- **R17.** `skills/unicorn/SKILL.md`, su copia `installer/backend/payload/SKILL.md` y la ayuda de la CLI (`main.rs`) no mencionan `web`, `curl`, `Invoke-WebRequest` ni `recall`. SKILL.md sigue con LF y menos de 450 tokens.
- **R18.** README, README.ES, AGENTS.md (sección Project) y la documentación viva describen el producto como es después del cambio, en presente y sin historia.
- **R19.** Los tests y contratos de lo eliminado se borran, y los que quedan pasan con la verificación completa de AGENTS.md.

## Continuidad

- `replace` · `breaking-approved`: memoria de sesiones, Sesiones Cloud, llama-server, web, `apis.toml` y claves se eliminan sin reemplazo en Desktop. Las claves de configuración, los comandos de la CLI y las pantallas del Manager de esas funciones desaparecen.
- `preserve` · `required`: búsqueda, lectura, ranking, Blink, reducción de salidas (incluido `last_user_text`), memoria corta (`recent.rs`) y memoria de archivos (`relations.db`, `unicorn memory explore|status|…` de archivos) funcionan igual; solo cambian nombres y lugar en el Manager.

## Decisiones y supuestos

- **Restos detectables (R15):** la tarea programada de la memoria de sesiones y, dentro de `~/.unicorn`, `memory/sessions.db` con sus archivos (`sessions-events.jsonl`, `sessions-setup.json`, `calibrate/`, `llama-server.log`), los modelos Gemma en `models/`, `llama/`, `tmp/sources.db` y `apis.toml`. *Supuesto corregible:* las claves viejas del almacén seguro (`UNICORN_KEY_*`) no se detectan ni se borran, porque haría falta mantener `go-keyring` solo para eso. El diálogo dice que se borran desde el administrador de credenciales del sistema.
- **Nombres en inglés:** «Relación de archivos» = «File relations»; pestañas «Salida» = «Output», «Archivos y búsqueda» = «Files and search», «Modelos» = «Models». *Supuesto corregible.*
- **Ids de pestañas en el catálogo de Rust** (`config/catalog.rs`, `tab`): `output`, `files`, más `models` solo en el Manager. Los grupos actuales se conservan y solo se mueven de pestaña. *Supuesto corregible.*
- **Ícono y lugar de Relación de archivos:** la página conserva el ícono `brain` y el id interno `memory`, así no cambian los enlaces internos. *Supuesto corregible.*
- **Usuarios actuales:** según el usuario, son 2 y van a borrar la instalación vieja; por eso no hay migración.

## Acuerdo

Dicho por el usuario el 20/12/2026:
- «quiero borrar todo lo relacionado a memoria y memoria CLOUD, SOLO dejar de esa sección "Relaciones de Archivos" la sección memoria se llamara "Relación de Archivos"… sale sesiones y sesiones cloud y se borra de avanzado llama-server, Sesiones Cloud, Memoria de Sesiones».
- «Sacamos tambien busquedas web, limpiamos las opciones avanzadas y API KEY no se pide mas ningunas en el Unicorn desktop».
- Avanzado: la pestaña Memoria no debería existir; agrupar las opciones de relación de archivos con las de archivos y búsquedas (motor semántico, búsqueda sin resultado, prioridad por archivo); «organizar para que no queden pestañas al pedo y reorganizar un poco avanzado».
- «"instalados" para dejar blink y blink-multilingual-64m medio al pedo… lo haria en avanzado una pestaña con la información».
- La lista de 23 puntos propuesta: «esta todo OK».
- Punto 22: «no es necesario hacer migración ni codigo legancy… Si configuracion no es compatible se crea denuevo… deja sin tocar archivos viejos, se ignoran y ya que cada usuario lo borre».
- Punto 23: «la desinstalación debe dar foco a lo nuevo SOLO si se da borrar, se puede dejar opcion de limpiar lo viejo si se detecta pero opcinal decición del usuario».
- Antes, en esta misma conversación, se descartaron la mejora de `recall` con franjas al estilo cloud y la exportación de la base de sesiones: quedan sin objeto al borrar la memoria de sesiones.

**Autorizaciones:** crear este spec. Implementar, autorizado el 20/12/2026: «implementa todo, ten en cuenta mantener el codigo con principio SOLID, limpiar y eliminar todo lo inservible.» Archivar, autorizado el 20/12/2026 junto con la versión: «archiva el spec, sube 0.0.1 de version y deja que yo commiteo (pasamelo), asegurate antes de que este actualizada la documetación.» Commit y push los hace el usuario.

## Aceptación general

- `unicorn --help` no lista `recall`, `web` ni `apis`. `unicorn curl …` es una herramienta no soportada, y el hook deja `curl https://example.com` sin reescribir, así que el agente lo corre tal cual (R2, R5; aceptación ajustada en el paso 02).
- Un hook de `WebSearch` de Claude pasa sin reemplazo (R6).
- El Manager muestra seis secciones en la barra lateral, Avanzado con Salida, Archivos y búsqueda y Modelos, y ninguna pantalla pide claves (R7–R13).
- Con un `~/.unicorn` que tiene restos viejos, instalar no los toca; desinstalar ofrece la casilla desmarcada y solo los borra si se marca (R15).
- Pasa la verificación completa de AGENTS.md (R19).

## Pasos

| Paso | Requiere | Estado |
|---|---|---|
| [01 · Núcleo y CLI sin memoria de sesiones](01-nucleo-sin-sesiones.md) | — | `done` |
| [02 · Núcleo, CLI y hook sin web ni claves](02-nucleo-sin-web-ni-claves.md) | 01 | `done` |
| [03 · Manager sin sesiones, web ni claves](03-manager-sin-sesiones-web-claves.md) | 01, 02 | `done` |
| [04 · Avanzado reorganizado, Relación de archivos y sin Instalados](04-avanzado-y-relacion-de-archivos.md) | 03 | `done` |

Los pasos van en serie porque comparten archivos (`config/`, `main.rs`, `SKILL.md`, vistas del Manager). La verificación completa de AGENTS.md se corre al cerrar cada paso.

## Cierre

- **Docs:** `.litespec/docs/` con `memoria.md` (solo Relación de archivos), `cli.md`, `hook.md`, `estado.md`, `instalador.md`, `index.md`, `architecture.md`, `benchmarks.md`, `busqueda.md` y `semantica.md`; `fuentes.md` y `reduccion.md` borrados. También README, README.ES y AGENTS.md. Los enlaces y anclas de esas notas no apuntan a nada borrado (revisado con un script).
- **Versión:** 0.5.19 en `Cargo.toml`, `Cargo.lock`, `installer/backend/build/windows/`, los scripts de compilación y los README, con su entrada en CHANGELOG y CHANGELOG.ES.
- **Verificación:** `./unicorn_build.ps1 --test` pasa (ver el paso 04).
- **Límites:** la ventana real del Manager no se revisó: Avanzado, Revisar modelos y la casilla de restos al desinstalar. `.litespec/prompt-unicorn-sources.md` y `prompt-unicorn-eval.md` son prompts viejos que hablan de web; quedan como están.
