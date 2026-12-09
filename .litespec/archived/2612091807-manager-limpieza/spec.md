# Manager: espaciado de la operación y código limpio (Svelte y Go)

Estado del cambio: **done** (2026-12-09).

## Pedido y acuerdo (2026-12-09)

Pedido: «del manager/installer, arreglar detalles: cuando se instala (actualiza) algunos cartelitos aparecen pisando objetos; dejar márgenes correctos». Además, revisar que el Svelte y el Go sean código limpio, sin duplicación y con responsabilidades claras, «sin refactorizar todo ni sobrecomplicar».

Después de la revisión (solo lectura, base `fcba23f`), el usuario respondió: «ok arreglemos todo, hacé un litespec detallado». Quiere código organizado, limpio, sin duplicación y fácil de leer. Los patrones se aplican solo si simplifican; si no, alcanza con extraer o abstraer lo que convenga. El alcance incluye todos los hallazgos, también los de prioridad baja y la división de archivos grandes.

Autorizaciones: implementación autorizada el 2026-12-09 («Aplicá todo»), pasos 01–06. Archivo autorizado el 2026-12-09 («Todo OK, archivá»).

## Alcance

- **Frontend** (`installer/frontend/src/`): `app.css`, `App.svelte`, `views/` (`Update`, `Wizard`, `Installed`, `Memory`, `Sessions`, `Advanced`, `LlamaArgs`, `Home`, `Stats`, `Settings`), `components/` (`OperationLog`, `OperationInline`, `OperationModal`, `NextSteps`, `ProviderRows`) y `lib/`.
- **Go** (`installer/*.go`, sin `frontend/`, `design/` ni `build/`).
- **Fuera de alcance:**
  - Cambiar el comportamiento de instalación, actualización, hooks o memorias.
  - Rediseñar visualmente lo que no sea espaciado.
  - Los bindings generados.
  - Unificar los métodos de servicio de Wails que son casi iguales entre las dos memorias (`MemoryCancel`/`SessionsCancel`, `List`, `Exclude`): Wails necesita uno por función y ya son delgados.

## Decisiones compartidas

- **Continuidad:**
  - `preserve`: el comportamiento visible y los formatos en disco (`registry.json`, `manifest.json`, `sessions` en `unicorn.toml`, `apis.toml`, hooks de cada cliente), la API del servicio que usa la ventana (nombres y firmas de `ManagerService`) y los textos de la interfaz.
  - `replace`: la organización interna (helpers, archivos y componentes nuevos).
  - Compatibilidad `required` solo hacia los bindings: si cambia una firma exportada, se regeneran y se ajusta el frontend en el mismo paso, aunque el objetivo es no cambiar ninguna.
- **Criterio de abstracción:** se extrae cuando el mismo bloque aparece 2 veces o más y la versión común queda más corta y se lee igual de clara. No se agregan interfaces, capas ni opciones que hoy no se usan.
- Lo que se reemplaza se borra en el mismo paso: funciones viejas, estilos en línea y comentarios desactualizados.
- **Orden y archivos compartidos:**
  - 01 → 02 tocan los mismos `.svelte`.
  - 03 → 04 → 05 → 06 tocan los mismos `.go`.
  - Las dos cadenas son independientes entre sí.

## Aceptación general

- Requeridos, sin errores ni avisos:
  - `cd installer && gofmt -l . && go vet ./... && go test ./...`
  - `cd installer/frontend && npm run check && npm run build`
- Si un paso cambia una firma exportada: `wails3 generate bindings` y que el diff de `frontend/bindings` quede solo en lo esperado.
- Prueba en la app (la hace el usuario con una compilación): actualizar desde un Manager descargado, instalar desde cero, y en las dos copiar un bloque de hooks. Nada se pisa y el toast no tapa botones.
- No hace falta `cargo` (no se toca Rust).
- **Verificado** (2026-12-09, todos los pasos juntos en el checkout):
  - `gofmt -l .` vacío; `go vet ./...` ok; `go test -count=1 ./...` ok.
  - `npm run check`: 0 errores y 0 avisos (190 archivos); `npm run build` ok.
  - `wails3 generate bindings -ts -i` solo cambia dos comentarios de documentación en `managerservice.ts`. Uno es el de `Uninstall`, que se corrigió. El otro es el de la edición de títulos del spec anterior, que no se había regenerado. Los bindings quedan regenerados.
  - Cambio total en `installer/`: 55 archivos, +869/−1371 líneas, sin contar los bindings.
- Prueba en la app: el usuario la reportó OK el 2026-12-09 («Todo OK»). No la verifiqué yo.
- `installer/build/windows/info.json` y `unicorn-manager.exe.manifest` figuran como modificados en el checkout, pero vienen de otro trabajo y no son parte de este cambio.

## Pasos

| Paso | Requiere | Estado |
|---|---|---|
| [01 Operación: espaciado y avisos que no se pisan](01-espaciado.md) | — | done |
| [02 Svelte: componentes y helpers compartidos](02-svelte.md) | 01 | done |
| [03 Go: escritura de archivos y validación de TOML](03-go-archivos.md) | — | done |
| [04 Go: hooks y editor de JSON](04-go-hooks-json.md) | 03 | done |
| [05 Go: errores en el idioma de la ventana y desinstalación](05-go-errores.md) | 04 | done |
| [06 Go: responsabilidades por archivo](06-go-archivos-por-tema.md) | 05 | done |

## Cierre (2026-12-09)

- **Pasos:** los seis hechos.
- **Verificación global en verde:**
  - Go: `gofmt`, `go vet`, `go test -count=1`.
  - Frontend: `npm run check` (0/0) y `npm run build`.
  - Bindings: regenerados con `wails3 generate bindings -ts -i`; solo cambiaron dos comentarios de documentación.
  - La prueba en la app la reportó OK el usuario.
- **Docs:**
  - `instalador.md`: rutas nuevas (`install.go` `update`, `profiles.go`, `archive.go`, `sessions_topics.go`, `llama_inventory.go`, `fsutil.go`, `writeChecked`, `env.cli`); además se corrigió un backtick que rompía el formato.
  - `hook.md`: `hooksKey` y `eventKeys`, la edición de `json_edit.go` que conserva el estilo del archivo, y el respaldo de `rewriteWithBackup`.
  - Pasos 01, 02 y 05: `Docs: none` (estilo y organización internos, o mensajes).
- **Desvíos acordados al aplicar (detalle en cada paso):**
  - `.notice` conserva su margen y lo anulan los contenedores con `gap`.
  - Una regla de adyacencia reemplaza a `.stack` en las vistas.
  - `Settings` mantiene su diálogo propio.
  - No se crearon `sessions_config.go` ni la tarjeta «Proyectos» compartida, porque habrían fragmentado sin simplificar (aclaración del usuario sobre SOLID).
- **Limitación:** `installer/build/windows/info.json` y `unicorn-manager.exe.manifest` aparecen modificados en el checkout, pero vienen de otro trabajo y no son parte de este cambio.
