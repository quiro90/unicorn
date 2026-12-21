# Unicorn Manager · Aplicar solo lo pedido, recuperar instalaciones a medias y avisar a tiempo

Estado del cambio: **done** (2026-12-07). Archivo autorizado el 2026-12-07 («archiva ambos spec, cualquier cosa luego itero»); la prueba en ventana real queda a cargo del usuario. Apply autorizado el 2026-12-07 («ok aplica todos los cambios»). Sale de la revisión del Manager del 2026-12-07 (hipótesis 1–6 de la revisión externa, contrastadas con el código). Pedido: «hacer un liteSPEC con todo … abarcaría todo lo que se pueda mejorar que has propuesto».

## Objetivo y acuerdo

Cada botón del Manager hace solo el trabajo que promete, no borra nada que la persona no pidió quitar y avisa lo que ella tiene que hacer en el momento en que lo necesita.

- **Aplicar cambios** (Agentes, Servicios API) escribe claves, `apis.toml`, skills y hooks, y quita lo desmarcado. No detiene el daemon, no copia binarios, no toca PATH ni accesos directos y no revisa modelos. Eso queda para **Instalar**, **Reaplicar instalación** y **Actualizar/Reinstalar**.
- Una clave se borra del almacén solo si la persona quitó ese proveedor. Un fallo al leer el almacén nunca se interpreta como «no hay clave».
- Una primera instalación interrumpida se reconoce como tal: al reabrir, vuelve el asistente con lo ya guardado y se puede reintentar. Las claves escritas en el asistente no se pierden por un fallo de descarga.
- Lo que la persona tiene que hacer en cada agente (aprobar hooks, reiniciar, agregar un hook a mano) aparece en la tarjeta del agente y en el resultado de la operación, no enterrado en el registro.
- Antes de desinstalar se ve qué se borra y cuánto ocupa, y la desinstalación detiene primero los procesos de Unicorn que siguen corriendo.
- Las páginas Agentes y Servicios API dicen en qué sección hay cambios sin aplicar.

**Continuidad:** `extend` los recorridos de instalación, modificación, recuperación y desinstalación. `replace` el Apply del administrador (hoy es la instalación completa), el borrado de claves por ausencia, los avisos por cliente como líneas del registro, el texto fijo de avisos de Agentes y la confirmación de desinstalación sin detalle.
**Compatibilidad:** `breaking-approved`. El Manager lo usa solo el autor; se prueba desinstalando y borrando `~/.unicorn` (y lo que quede en los agentes) para instalar de cero. `installations.json` cambia de formato sin migración ni lector doble; los contratos Go↔Svelte se reemplazan con sus bindings.

## Criterios de implementación y revisión

- Sin capas nuevas: el cambio principal es partir `configureInstall` en dos funciones con nombre propio y que cada método del servicio llame a las que le corresponden. Se borra el parámetro `applyProviders bool`.
- Cada regla con una sola fuente de verdad: los avisos por cliente viven en la tabla `clients` (Go) y la ventana los recibe por `State`; la lista de lo que se desinstala sale de `detect` (Go) y la ventana la muestra; las claves se leen del almacén, no del registro.
- Si cambia un contrato entre Go y Svelte: definición, bindings (`wails3 generate bindings -clean -ts -i -d frontend/bindings`), consumidores y tests en el mismo paso, y se retira lo sustituido.
- Cada paso borra los helpers, textos y tests que su cambio deja obsoletos, y actualiza `.litespec/docs/instalador.md` (y `estado.md` si cambia un archivo) en ES/EN cuando corresponde.
- Tests con estado aislado (`UNICORN_HOME`, `keyring.MockInit()` / `MockInitWithError`, entorno inyectado). Un paso se da por verificado revisando su diff además de correr las comprobaciones.

## Antecedentes y límites

Base: [flujo de instalación](../../archived/2612070319-manager-flujo-instalacion/spec.md) (apertura, reemplazo, claves en borrador, recuperación) y [actualizar y ventana](../../archived/2612070235-manager-actualizar/spec.md). Se conservan: tabla única de clientes, `environment` inyectable, fusión mínima de JSON con `.bak-unicorn`, claves solo en el almacén (`sensitive`), una operación a la vez, descargas `.part` + sha256, validación de `unicorn.toml`/`apis.toml` con Rust antes de renombrar y el bloqueo de versiones inferiores.

Fuera: reanudar descargas con `Range` (hoy un archivo cortado se baja de nuevo; se mide antes de decidir), test runner de frontend, rediseño visual, actualizador remoto.

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| 01 | [Aplicar la selección sin reinstalar](01-aplicar-sin-reinstalar.md) | — | done |
| 02 | [Borrar claves solo por pedido explícito](02-claves-por-pedido.md) | 01 | done |
| 03 | [Instalación completa recién al final y reintento](03-instalacion-completa.md) | 01, 02 | done |
| 04 | [Próximos pasos por agente en un solo lugar](04-proximos-pasos.md) | 01 | done |
| 05 | [Desinstalar sabiendo qué se borra](05-desinstalar.md) | 02 | done |
| 06 | [Cambios sin aplicar por sección](06-cambios-por-seccion.md) | 01 | done |

Orden sugerido: 01 → 02 → 03 → 04 → 06 → 05. 04 y 06 tocan vistas distintas y pueden ir en paralelo después de 01.

## Aceptación de conjunto

1. Con `unicorn.exe` en uso por un agente y sin red, cambiar un agente o agregar una clave en el administrador termina bien, sin detener el daemon ni revisar modelos. **Reaplicar instalación** sigue reparando todo (binario, modelos con sha256, PATH, acceso directo, skills y hooks).
2. Con el almacén fallando al abrir y recuperado antes de aplicar un cambio en Agentes, ninguna clave se borra. Quitar un proveedor y aplicar sí borra la suya.
3. Cortar la red durante la descarga de modelos en la primera instalación, cerrar y reabrir el Manager (el descargado y el instalado): vuelve el asistente con los agentes y las claves ya guardados, y **Reintentar** termina la instalación reutilizando lo verificado.
4. Al instalar Codex, Qoder y Copilot, la pantalla final y la tarjeta de cada uno dicen qué hacer. Un `settings.json` con comentarios (JSONC) aparece como acción manual con el bloque a copiar, también en la pantalla final.
5. El diálogo de desinstalación lista skills, hooks, claves, acceso directo, tarea programada y los datos de `~/.unicorn` con su tamaño (notas de sesiones, memoria de archivos, Blink, Gemma, `llama-server` propios). Con una exploración o una corrida de sesiones en curso, la desinstalación las termina y borra la carpeta.
6. Marcar un agente y navegar a Servicios API muestra «También hay cambios en Agentes»; el menú lateral marca las dos páginas con cambios. Sin cambios, **Aplicar cambios** está deshabilitado.

**Verificación.** `gofmt -l .`, `go vet ./...`, `go test ./...` en `installer/`; `npm run check` y `npm run build` en `installer/frontend`; `cargo test --workspace` solo si el paso 05 toca el CLI. Recorridos en ventana real (Windows): los seis de arriba, desde una instalación de cero. Pedir autorización antes de descargas o verificaciones de más de un minuto.

## Verificación global (2026-12-07)

- `installer`: `gofmt -l .` vacío; `go vet ./...` y `go test ./...` ok. `installer/frontend`: `npm run check` (0 errores, 0 avisos) y `npm run build` ok. Bindings regenerados con `wails3 generate bindings`. No se tocó Rust: `cargo test` no hacía falta.
- Tests Go nuevos: `TestApplyOnlyWritesTheSelection` (sin `stopEngine`, modelos ni copia de binario; nota de Qoder una sola vez; `Reapply` sigue completo), `TestAnInterruptedInstallIsResumed` (clave y agentes guardados, `partial`, el reintento completa), `TestAnUnreadableStoreNeverDeletesKeys` (secuencia de la hipótesis 2), `TestModifyKeepsStoredKeyAndDropsRemoved` (`Remove`), `TestUninstallPreviewListsWhatIsLost` y `TestUninstallStopsRunningMemoryAndRemovesALeftoverHome`; `TestHooksJSONCIsNotTouched` ahora exige el paso manual con el bloque.
- Decisiones al implementar:
  - Servicio: `Install` (asistente) y `Apply` (administrador, exige instalación completa); `Reapply` = `Install` con lo aplicado. `Install`, `Apply`, `Reapply` y `Update` devuelven `Result{next, reset}`.
  - `apis.toml` va con las claves (en `install` y `applySelection`), no en `installIntegrations`: así `Update` no lo reescribe sin un parámetro especial.
  - Modelos al final: el CLI sin Blink deja el grupo léxico (`neural.rs`, test `a_missing_model_leaves_its_group_lexical_and_warns`).
  - Con una instalación completa, `newPlan` frena si el almacén no responde (evita reescribir `apis.toml` sin los proveedores). En la primera instalación no se exige: sin almacén se puede instalar sin proveedores.
- Ventana real: pendiente (recorridos de la aceptación de conjunto, desde una instalación de cero).

## Pendientes conocidos

- Resuelto el 2026-12-07 («me parece bien que lo corrijas»): Cancelar y Desinstalar terminan la corrida con lo que lanzó (`killTree`: `taskkill /T /F` en Windows, el grupo de procesos en Unix), sin tocar Rust. `TestKillTreeEndsTheChildren` lo prueba con procesos reales y destapó un error previo: en Windows, si el job no deja salir, el segundo intento de `startDetached` fallaba con «exec: already started»; ahora arma otro `Cmd`. Queda fuera una corrida que muere por otra vía (Administrador de tareas): su `llama-server` sigue vivo.
- Sin test runner de frontend: `ApplyBar`, `NextSteps`, el asistente retomado y la vista previa solo tienen comprobación de tipos.
- Reanudar descargas con `Range` sigue fuera.
- Tarea programada de Windows (2026-12-07, «espero un comportamiento similar en los 3 sistemas»): se crea desde XML con `DisallowStartIfOnBatteries` y `StopIfGoingOnBatteries` en `false` y `StartWhenAvailable`; antes, con `/SC MINUTE`, no corría con batería. Verificado registrando una tarea de prueba deshabilitada (sin administrador) y borrándola. La tarea ya instalada cambia al activar de nuevo la memoria de sesiones o al cambiar el intervalo.
