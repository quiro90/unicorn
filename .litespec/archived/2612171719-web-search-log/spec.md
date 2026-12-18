# Registro de búsquedas web y renombre a «Búsquedas Web»

Estado `done` · Explore confirmado y archivado el 17/12/2026

## Objetivo

Registrar localmente qué pidió la IA en la web y qué proveedor respondió o falló (1 fila por proveedor, incluso en paralelo), con tope configurable desde **Avanzado › Web** (50 por defecto, 0–500) y una tabla simple debajo de los proveedores en Unicorn Manager. Además, renombrar la sección **Servicios API** a **Búsquedas Web** para distinguirla de las API de Memoria (Sesiones Cloud).

## Alcance

**Entra:**
- Clave `[web] log_limit` (`0..=500`, paso `1`, por defecto `50`) en `unicorn.toml` y en el catálogo de Avanzado.
- Tabla `web_log` en `~/.unicorn/tmp/sources.db`, con retención automática y recorte al bajar el límite o apagarlo (`0`).
- Registro de 1 fila por proveedor en búsquedas (`unicorn web "consulta"`) y en lecturas de página (`unicorn web URL` y `curl`/`wget`/`iwr` capturados como lectura web).
- Comandos puente en `unicorn apis` (`--log`, `--log-clear`, `--log-trim`) para el Manager.
- Tabla de registros debajo de los proveedores en Unicorn Manager, con **Recargar** y **Vaciar**, más el renombre completo de **Servicios API** → **Búsquedas Web** (es) / **Web search** (en).
- Actualización de `.litespec/docs/fuentes.md`, `.litespec/docs/instalador.md` y `.litespec/docs/estado.md`.

**Fuera de alcance:**
- Guardar el texto completo de la respuesta o de las páginas leídas.
- Cifrar la tabla local (vive en `~/.unicorn/tmp/sources.db`, igual que el resto del estado local).
- Registrar descargas (`curl -O`/`iwr -OutFile`), envíos directos (`POST`/`PUT`/etc.) o las bajadas internas de páginas que hace el lector para armar extractos de una búsqueda.
- Cambiar el nombre de `apis.toml`, los ids de claves en el almacén seguro o el identificador interno de página `api` en Svelte.

## Continuidad

- `extend` · `required`: `unicorn.toml` (nueva clave opcional `[web] log_limit`), `unicorn apis` (flags nuevos sin alterar el JSON actual), flujo de claves/prioridad/pausas y búsqueda web.
- `replace` · `breaking-approved` (caché y salud son descartables, regla del repo): `tmp/sources.db` sube `SCHEMA_VERSION` de `3` a `4` y agrega `web_log`. Las etiquetas visibles «Servicios API» / «API services» se reemplazan por «Búsquedas Web» / «Web search».

## Requisitos

- **R1.** `[web] log_limit` existe en `Config` (`WebLimits`), `layer.rs` y `config/catalog.rs` (pestaña `web`, grupo `web`, unidad `entries`, entero `0..=500`, paso `1`, por defecto `50`).
- **R2.** `~/.unicorn/tmp/sources.db` incorpora la tabla `web_log` (`id`, `at`, `agent`, `query`, `url`, `provider`, `error`, `ms`, `chars`). Nunca guarda respuestas, claves ni cabeceras.
- **R3.** Cada operación web anota **1 fila por proveedor efectivamente consultado**, aunque corran en paralelo: cada API inteligente intentada (`answers.rs`), cada motor web ejecutado (gratuitos y motores con clave de `PaidChain`), y `direct` en `unicorn web URL` o `curl`/`wget`/`iwr` leídos como página (`read_url`). No se anotan proveedores salteados por estar ya en pausa/deshabilitados ni las bajadas internas de páginas para armar extractos de búsqueda. Un error al escribir el log nunca rompe ni bloquea la salida web.
- **R4.** Con `log_limit > 0`, al insertar se borran las filas más viejas por encima del tope; con `log_limit == 0`, no se inserta. Al guardar en Avanzado un límite menor se recortan de inmediato las filas sobrantes; con `0` se vacían todas.
- **R5.** `unicorn apis` admite `--log` (JSON `{limit, entries}`, ordenadas de la más nueva a la más vieja; sin crear `sources.db` si no existe), `--log-clear` (vacía `web_log`) y `--log-trim` (recorta al `web.log_limit` vigente).
- **R6.** En Unicorn Manager, «Servicios API» / «API services» pasa a **Búsquedas Web** / **Web search** en navegación, vista, barra de aplicar, cambios sin guardar, Resumen, asistente y desinstalación (claves de Búsquedas Web).
- **R7.** En **Avanzado › Web**, `web.log_limit` se muestra como **Registros de búsquedas** / **Search logs** (unidad `registros` / `entries`), editable por teclado o paso `1` entre `0` y `500`.
- **R8.** En **Búsquedas Web**, debajo de los proveedores, se muestra una tabla log simple con columnas Fecha, Asistente, Consulta, Dirección, Proveedor, Estado/Fallo, Tiempo y Texto, botones **Recargar** y **Vaciar** (con confirmación), estado vacío y aviso con enlace a *Avanzado › Web* cuando `limit == 0`.
- **R9.** La documentación viva (`fuentes.md`, `instalador.md`, `estado.md`) refleja la tabla, la opción de Avanzado y el nuevo nombre de la sección.

## Decisiones y supuestos

- **Tabla y columnas:** `web_log` en `tmp/sources.db` sin cifrado local. Al ser 1 fila por proveedor, el campo `error` reemplaza la lista de fallos previos de Cloud: si un proveedor falló y el siguiente respondió, quedan ambas filas en orden cronológico (la que falló con su motivo corto y `chars = 0`, y la que respondió con `error = ""` y sus `chars`).
- **Asistente (`agent`):** `crates/unicorn-core/src/agent.rs` suma `agent::name() -> Option<String>` con el nombre corto (ej. `claude`, `codex`, `cursor`, sin PID ni id de sesión); vacío (`—` en la UI) si no se identifica.
- **Tamaño (`chars`):** caracteres devueltos por ese proveedor (texto de la respuesta en API inteligente; suma de títulos y descripciones de los resultados en un motor de búsqueda; caracteres extraídos del documento en `read_url`; `0` en fallos).
- **Respuestas en caché:** se anotan igual si el proveedor devolvió resultado (su `ms` será ~0 ms), porque el pedido pasó por ese proveedor. *(Supuesto corregible si se prefiere omitir aciertos de caché.)*
- **Idioma inglés del renombre:** `Web search` (coherente con el resto del Manager, que ya usa «Web search» en Resumen y Avanzado). *(Supuesto corregible.)*
- **Desinstalación:** al vivir en `tmp/sources.db`, `web_log` cae en `groupAlways` (se borra al desinstalar junto con cachés y temporales, sin agregar casilla nueva).

## Acuerdo

Confirmado el 17/12/2026 con las respuestas del usuario:
1. Registrar todo lo que pasa por web (búsquedas + lecturas de URL + `curl`/`wget`/`iwr` capturados como página).
2. Registrar 1 fila por proveedor aunque corran varios en paralelo.
3. Guardar la tabla en `~/.unicorn/tmp/sources.db` junto a caché, salud y pausas.
4. Opción en **Avanzado › Web** («Registros de búsquedas»), rango `0..=500`, paso `1` / teclado numérico, por defecto `50`.
5. Mostrar la tabla debajo de los proveedores en Unicorn Manager y renombrar «Servicios API» a **Búsquedas Web**.

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| 01 | [Config, tabla `web_log`, registro por proveedor y CLI puente](01-core-y-cli.md) | — | done |
| 02 | [Manager (tabla, Avanzado y renombre a Búsquedas Web) y docs](02-manager-y-docs.md) | 01 | done |

## Aceptación global

1. Con `web.log_limit = 50` (defecto), una búsqueda web con motores en paralelo y/o API inteligente guarda 1 fila por cada proveedor ejecutado en `tmp/sources.db`, incluyendo el fallo si uno falló antes de que respondiera el siguiente, sin guardar la respuesta ni claves.
2. Una lectura `unicorn web URL` (y `curl`/`iwr` leído como página) guarda 1 fila con `url`, `query` (si hubo) y `provider = "direct"`.
3. Al bajar `web.log_limit` en **Avanzado › Web**, las filas excedentes se recortan al guardar; con `0` se vacían todas y nuevas búsquedas no anotan nada.
4. En Unicorn Manager la sección se llama **Búsquedas Web** en todas las vistas, muestra la tabla debajo de los proveedores con **Recargar** y **Vaciar**, y no rompe ningún flujo existente de agentes, claves ni desinstalación.

## Verificación global

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm --prefix installer/frontend run check
npm --prefix installer/frontend run build
gofmt -l installer/backend
go -C installer/backend vet ./...
go -C installer/backend test ./...
```

Todo aislado con `UNICORN_HOME` temporal, `keyring.MockInit()` y servidores locales en `127.0.0.1`. Verificación visual y funcional en Unicorn Manager confirmada por el usuario el 17/12/2026 («anda todo ok»).

## Documentación viva actualizada

- [fuentes.md](../../docs/fuentes.md): `web_log` en `tmp/sources.db`, `[web] log_limit` (`0..=500`, defecto `50`) y flags `--log`, `--log-clear`, `--log-trim` de `unicorn apis`.
- [instalador.md](../../docs/instalador.md): renombre a **Búsquedas Web**, métodos `WebSearchLogs`/`ClearWebSearchLogs`, tabla `WebSearchLogs.svelte` debajo de los proveedores y recorte automático al cambiar `web.log_limit`.
- [estado.md](../../docs/estado.md): `web_log` en la entrada de `tmp/sources.db`.
- [index.md](../../docs/index.md): sin cambios necesarios (ya enlaza esas tres notas sin referencias obsoletas).

## Autorizaciones

| Qué | Estado |
|---|---|
| Implementación | Dada el 17/12/2026 |
| Descargas | No hace falta |
| Archivar | Dada el 17/12/2026 |
| Commit o push | Pendiente |
