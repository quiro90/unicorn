# 03 · Memorias para ver y actuar

Requiere: 02 (pestaña Memoria y pestaña inicial en Avanzado).

## Resultado

Las vistas de Memorias (`installer/frontend/src/views/Memory.svelte` y `Sessions.svelte`) quedan para ver y actuar, sin selectores:

- **Se queda:** métricas, «Procesar ahora» / «Explorar relaciones» con progreso y cancelar, la barra de espacio usado y su explicación, «Vaciar», y la lista de proyectos → temas → notas (con filtro, excluir y borrar), bien a la vista.
- **Se va:** el selector «Intervalo» (Sesiones › Procesar), el selector «Tope» (Sesiones › Espacio) y el de la memoria de archivos (`setBudget` en `Memory.svelte`).
- **Nuevo:** en cada tarjeta que tenía un selector, un enlace «Ajustar en Avanzado» que abre Avanzado › Memoria. La tarjeta muestra el valor actual en texto («cada 30 min», «tope 500 MB»).
- El asistente de activación (`Sessions.svelte`, paso 3 «Frecuencia») no cambia.

## Tareas

- [x] Sacar los selectores y su código sin uso (`setBudget`, `BUDGETS`/`INTERVALS` si solo los usa el selector; el asistente sigue usando `INTERVALS`).
- [x] Enlace «Ajustar en Avanzado» con el valor actual.
- [x] Docs vivas: `.litespec/docs/instalador.md` (pestañas de Avanzado, qué se guarda dónde, Memorias sin selectores) y `.litespec/docs/memoria.md` si menciona dónde se cambian el intervalo o los topes (no lo menciona: sin cambios).

## Aceptación

- `npm run check` y `npm run build` pasan.
- En el Manager (lo verifica el usuario): Memorias no tiene selectores; el enlace abre Avanzado › Memoria; proyectos y temas se abren como hoy.

## Implementación

- El enlace usa `app.requestPage('advanced', 'memory')` (respeta un borrador sin guardar de otra página) y Avanzado toma la pestaña con `app.takeTab`.
- Verificación: `npm run check` (0 errores), `npm run build` (ok). Falta la verificación en la ventana real (la corre el usuario).

Docs: instalador.md — Memorias es para ver y actuar; los topes y el intervalo se ven en texto con «Ajustar en Avanzado».
