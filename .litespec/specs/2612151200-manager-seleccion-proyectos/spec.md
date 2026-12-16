# Manager: excluir y eliminar varios proyectos a la vez

**Estado:** implementing (implementado y verificado; falta la prueba en la ventana real y archivar)

## Objetivo

En Memorias › Relaciones de archivos y Memorias › Sesiones, marcar uno o varios proyectos y excluirlos, incluirlos o eliminarlos juntos. Reemplaza los botones Excluir y Borrar de cada fila.

**Fuera de alcance:** Sesiones Cloud, la selección de temas o archivos dentro de los popups y el formato de las bases.

## Continuidad

- `replace`: los botones por fila, `MemoryForgetProject` y el tipo `project` de `SessionsForget`. `extend`: `--project` se puede repetir en `forget`, `exclude`, `sessions-forget` y `sessions-exclude`. `preserve`: borrar un archivo, una relación, un tema o una nota, y vaciar.
- Compatibilidad: `not-applicable`. La CLI `unicorn memory` es interna del Manager y los dos se instalan juntos.

## Acuerdo

Explore confirmado (2026-12-15): la persona pidió el cambio y aprobó la propuesta («Sí, avanzá»), que también autoriza implementarla. Archivar y commitear no están autorizados.

- Cabecera: Proyectos · Marcar todos · Excluir · tachito · filtro. El ícono de carpeta marca la fila.
- **Marcar todos** actúa solo sobre lo filtrado; con todo lo visible marcado, lo desmarca.
- Excluir y eliminar se habilitan desde 1 marcado y se bloquean durante una exploración o corrida.
- Si todos los marcados están excluidos, el botón dice **Incluir**. Con una mezcla dice **Excluir** y afecta solo a los que faltan.
- Cambiar el filtro conserva lo marcado. Los botones cuentan todo lo marcado y la confirmación lista cada ruta, también las que el filtro oculta.
- Excluir pide confirmación porque borra lo guardado; Incluir, no.
- Eliminar un proyecto excluido en Sesiones también le quita la exclusión, como en Relaciones.
- Cada acción es una sola transacción: se aplica a todos o a ninguno.

## Tareas

- [x] Núcleo y CLI: `--project` repetible; `sessions::store::forget_project` quita la exclusión.
- [x] Go: métodos con varios proyectos y límite por el largo de la línea de comandos de Windows; bindings regenerados.
- [x] Interfaz: `lib/projects.svelte.ts` (selección, nuevo) y `components/ProjectList.svelte` (lista, nuevo) en las dos vistas.
- [x] Documentación: `instalador.md` y `memoria.md`.

## Aceptación

- Con A y B marcados, la CLI recibe una sola llamada con los dos. Test de Go.
- Excluir A y B, y eliminarlos después, los saca del listado en las dos memorias. Test de la CLI con `UNICORN_HOME` propio.
- `forget --file` con dos proyectos falla y no borra nada. Test de la CLI.
- Con un filtro, «Marcar todos» no toca lo oculto, y lo marcado antes sigue contando. Test de la interfaz.
- Verificación de [AGENTS.md](../../../AGENTS.md#verification) sin errores.

## Resultados

- Verificación completa de `AGENTS.md`, más `npm --prefix installer/frontend test`: sin errores.
- Interfaz real en un navegador con el servicio simulado, en las dos subpestañas: filtrar y marcar, mezcla, confirmación con rutas ocultas, fallo que conserva lo marcado, incluir sin preguntar, eliminar, y tema claro y oscuro.
- **Pendiente (lo corre la persona):** probarlo en la ventana de Wails con memorias reales.

**Docs:** `instalador.md` (Lista de proyectos, `memoryProjects`, `maxListArgs`) y `memoria.md` (varios `--project` en una transacción; borrar un proyecto quita su exclusión).