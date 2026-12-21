# 04 · Avanzado reorganizado, Relación de archivos y sin Instalados

Estado `done` · Requiere: 03 · Covers: R9, R10, R12, R13, R18 (Manager), R19

## Resultado

La barra lateral queda con Resumen, Agentes, Estadísticas, Relación de archivos, Configuración y Avanzado. Avanzado tiene las pestañas Salida, Archivos y búsqueda, y Modelos. La información de Blink vive en Avanzado › Modelos.

## Contexto

- Las pestañas y los grupos de Avanzado vienen de Rust: `crates/unicorn-core/src/config/catalog.rs` (`BOUNDS`: `tab`, `group`) y `catalog()`, que inserta `search.exclude` después del grupo `noise`. El Manager los agrupa con `groupsOf` (`lib/advanced/values.ts`); los nombres e íconos de los grupos están en `lib/advanced/labels.ts` (`groups`).
- **Reparto** (grupos actuales → pestaña nueva):
  - `output`: los grupos de salida y porcentajes, `extras` (related) y `run` (`search.max_files`, `run.max_lines`, `run.timeout_secs`).
  - `files`: `noise` (con el nombre «Prioridad por archivo»), `exclude`, `strikes` (con el nombre «Búsqueda sin resultado»), `semantic` y `files` (con el nombre «Relación de archivos»: `output.often_used_max`, `memory.relations_mb`, `memory.recent_secs`).
- **Modelos** no tiene claves del catálogo: muestra lo de `views/Installed.svelte` › Modelos para Blink (estado, carpeta, integridad SHA-256, «Revisar modelos») con las mismas llamadas de `ManagerService`.
- `Memory.svelte` pasa a ser la página Relación de archivos: el contenido de la pestaña `files` sin `Tabs`. Conserva el id `memory` y el ícono `brain` (supuesto en spec.md). `app.requestPage('advanced', 'memory')` y otros enlaces a la pestaña vieja apuntan a `('advanced', 'files')`.
- El catálogo queda con los nombres de pestaña de spec.md (`output`, `files`); `models` es solo del Manager.

## Tareas

- [x] `catalog.rs`: pestañas `output` y `files` con el reparto de arriba; los tests del catálogo (Rust y `contract_test.go`, `advanced_test.go`) con los ids nuevos.
- [x] `Advanced.svelte`: `TABS = ['output', 'files', 'models']`, con sus etiquetas y sin el bloque especial de `memory`. Texto del encabezado y de «Restablecer todo» sin memorias de sesiones.
- [x] Pestaña Modelos: componente nuevo (por ejemplo `components/BlinkModels.svelte`) con lo de Instalados › Modelos para Blink.
- [x] `labels.ts`: nombres e íconos de los grupos nuevos («Prioridad por archivo», «Búsqueda sin resultado», «Motor semántico», «Relación de archivos» y los de Salida); texto de `memory.recent_secs` sin `recall`.
- [x] Borrar `views/Installed.svelte` y `installed` de `navigation.ts`; los enlaces que llevaban a Instalados van a Avanzado › Modelos (por ejemplo desde Resumen).
- [x] `navigation.ts`: `memory` con la etiqueta «Relación de archivos» / «File relations»; orden de la barra de R9, que también ordena Ctrl+1…6 (actualizar el comentario «Ctrl+1…8»).
- [x] `Memory.svelte`: sin pestañas; encabezado y textos como Relación de archivos; comentario de módulo al día.
- [x] Docs: `instalador.md` (barra lateral, Avanzado y sus pestañas, Relación de archivos, sin Instalados) y `memoria.md` con el nombre nuevo. README, README.ES y AGENTS.md (sección Project: salen Web y Session memory, y la frase sobre LLM) describen el producto final.
- [x] Verificación completa de AGENTS.md (`./unicorn_build.ps1 --test`).

## Aceptación

- La barra lateral muestra 6 secciones en el orden de R9 y Ctrl+1…6 las abre en ese orden.
- Avanzado › Salida, Archivos y búsqueda y Modelos muestran exactamente las opciones de R12, y ninguna de R13 (`unicorn settings` no devuelve `web.*`, `recall.*` ni `sessions_cloud.*`).
- Avanzado › Modelos muestra los dos Blink con su estado, y «Revisar modelos» funciona como antes.
- Relación de archivos muestra métricas, explorar, espacio y la lista de proyectos, sin pestañas.
- La verificación completa pasa. La revisión visual en el Manager la hace el usuario.

## Para continuar

Hecho el 20/12/2026.

- `unicorn settings` devuelve solo las pestañas `output` (11 claves) y `files` (13), sin `web.*`, `recall.*` ni `sessions_cloud.*`. Los grupos de `files` son noise, exclude, strikes, semantic y relations. `contract_test.go` se borró en el paso 03; `advanced_test.go` y `tests/advanced.test.mjs` cubren los ids nuevos.
- `Advanced.svelte` tiene las pestañas Salida, Archivos y búsqueda y Modelos. Modelos es `components/BlinkModels.svelte`, con «Revisar modelos» y su progreso en la pestaña.
- `navigation.ts` ordena Resumen, Agentes, Estadísticas, Relación de archivos, Configuración y Avanzado (Ctrl+1…6); `tests/window.test.mjs` lo comprueba. `Memory.svelte` no tiene pestañas.
- Verificación completa: `./unicorn_build.ps1 --test` pasa (5:46, genera `out/unicorn.exe` y `out/unicorn-manager.exe`). Una primera corrida falló en `engine::tests::it_closes_after_the_idle_time_and_each_request_renews_it`, un test de tiempos que este cambio no toca. Pasó en las otras tres corridas.
- La revisión visual en el Manager real queda para el usuario.

Docs: `instalador.md`, `memoria.md`, `index.md`, README, README.ES y AGENTS.md.
