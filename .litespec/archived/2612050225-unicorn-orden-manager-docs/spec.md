# Unicorn · Orden del Manager (Go) y docs breves

Estado del cambio: **done** (2026-12-05). Implementación autorizada («Aplicá el spec», 2026-12-05); archivo autorizado («Archivá el spec», 2026-12-05).

## Objetivo

El código Go de `installer/` queda más fácil de leer y de cambiar, **sin cambiar lo que hace**: lo que se sabe de cada cliente está en una sola tabla, sin funciones duplicadas, cada archivo con una responsabilidad y sin código muerto ni comentarios viejos. Los docs de `.litespec/docs/` quedan breves y por tema, para que la IA encuentre rápido un flujo central y sus excepciones, sin historia adentro.

Fuera de alcance: Rust, el frontend Svelte (salvo que `npm run check` lo pida), partir `package main` en paquetes, y unificar `config.toml` con `unicorn.toml` (se documenta como trampa, no se cambia).

## Acuerdo (Explore)

- Pedido del usuario (2026-12-05): analizar el proyecto, explicar el flujo de instalación a uso, revisar el Go (buenas prácticas, separación de responsabilidades "sin exagerar", código limpio) y revisar que los docs estén al día y sean breves, por tema, con lo funcional de los flujos centrales y sus pequeñas excepciones. "No quiero que el código cambie comportamiento tampoco una refactorización profunda".
- El análisis de esta sesión propuso los puntos que forman los pasos 01–04; el usuario respondió **"Sí, armá el spec"**. Explore confirmado.
- **Decisión de este spec (revisable):** `bench-dev/` se mueve de `.litespec/docs/bench-dev/` a `bench/dev/` (el kit de medición ya vive en `bench/`). Se actualizan solo las rutas de los enlaces que apuntan ahí, también en `archived/`, para que no queden rotos; el contenido archivado no cambia.
- **Único cambio visible aceptado:** el texto de los errores que ve la persona sale en el idioma elegido (paso 03). Ningún flujo, archivo escrito ni formato cambia.

## Continuidad

- `preserve`: comportamiento del Manager. Métodos y tipos exportados de `ManagerService` (y por lo tanto `frontend/bindings/`), `installations.json`, entradas de hooks en el JSON de cada cliente, rutas de skills, claves e ids del almacén, `unicorn.toml` (`[ui] language`, `[memory] relations_mb`), PATH, acceso directo, modelos. Compatibilidad **required** para todo eso.
- `replace`: la organización interna de `installer/*.go` y el formato de las notas de `.litespec/docs/`.
- Se borra: `storedProviders` (`keys.go`), `config.go` (absorbido por `unicorn_toml.go`), las secciones "Historia" y el detalle de lo hecho en `index.md` (la historia queda en `archived/` y git).
- Conflicto posible: el spec activo [unicorn-memoria-sesiones](../../specs/2612041421-unicorn-memoria-sesiones/spec.md) tiene en borrador los pasos 06 (Manager) y 07 (docs). Si avanzan antes que este cambio, este se rebasa sobre ellos; si este cierra primero, aquellos usan la estructura nueva.

## Aceptación global

- `cd installer && gofmt -l . && go vet ./... && go test ./...` sin salida de gofmt y todo en verde; los 64 `Test*` actuales (incluido `TestMain`) siguen pasando sin cambiar lo que comprueban (solo se pueden mover o renombrar helpers).
- `cd installer/frontend && npm run check && npm run build` en verde y `git diff installer/frontend/bindings` vacío.
- El test nuevo del paso 02 (destinos por cliente) pasa **antes y después** de la tabla única.
- `.litespec/docs/index.md` tiene menos de 40 líneas; cada nota sigue la estructura del paso 04 y no tiene enlaces rotos.

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| 01 | [Archivos con una responsabilidad y sin duplicaciones](01-orden-go.md) | — | done |
| 02 | [Tabla única de clientes](02-tabla-clientes.md) | 01 | done |
| 03 | [Errores en el idioma elegido](03-errores-idioma.md) | 01 | done |
| 04 | [Docs breves por tema](04-docs.md) | 01, 02, 03 | done |

Verificación de cada paso Go: los comandos Go de la aceptación global.

## Verificación del cambio (2026-12-05)

- `gofmt -l .` sin salida; `go vet ./...` y `go test -count=1 ./...` en verde (66 `Test*`: los 64 de antes con sus aserciones, más `TestClientTargets` y `TestErrorsFollowTheLanguage`).
- `wails3 generate bindings` sin diferencias; `npm run check` (0 errores, 0 avisos) y `npm run build` en verde.
- `TestClientTargets` pasó antes y después de la tabla única. Enlaces relativos: 0 rotos. `index.md`: 31 líneas.
- Rust sin cambios (no se corrió `cargo`).
- Sin verificar: la ventana real (instalar, modificar, desinstalar) en Windows, igual que antes de este cambio.
- Ajenos a este cambio: `assets/*.png` aparecieron reescritos (más livianos) a las 01:40 por un proceso externo; no se tocaron.

## Cierre

- **Docs:** actualizados dentro del paso 04 con los hechos verificados de cada paso: [instalador.md](../../docs/instalador.md) (archivos del paso 01, tabla de clientes, errores traducidos), [estado.md](../../docs/estado.md) (nueva, enlazada en [index.md](../../docs/index.md) y `AGENTS.md`), [benchmarks.md](../../docs/benchmarks.md) (`bench/dev/`), y `cli`, `busqueda`, `semantica`, `fuentes`, `memoria` sin historia.
- **Conciliado:** nombres finales (`model.bytes()`, `lookupClient`, `Client.hook`); en el paso 03, `lang` llega a las funciones que arman el mensaje; la aceptación de `bench-dev` del paso 04 excluye el texto archivado.
- **Límites:** la ventana real en Windows sigue sin probar; quedan en español los errores internos de `readTOML`, `json_edit.go`, `defaultEnvironment` y `loadCatalog`.
- Cierre: **closed** (2026-12-05).
