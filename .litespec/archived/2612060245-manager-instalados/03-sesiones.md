# 03 · Sesiones: franja de estado, activación en 3 pasos, Avanzado solo flags

## Resultado

`views/Sessions.svelte` (dentro de Memorias) queda así.

**Sin activar:** una sola tarjeta con tres pasos numerados.
1. **Motor:** la lista de `plan.found` más la descarga de la build.
   - La preseleccionada lleva «Recomendado» y un porqué corto: «al día · Vulkan» o «se descarga · Vulkan».
   - Cada opción muestra aceleración y origen.
   - Un enlace «Gestionar en Instalados» lleva a `installed`.
2. **Modelo:** nombre, tamaño y si ya está descargado.
3. **Frecuencia:** el intervalo.

Abajo quedan el total a descargar y el botón **Activar**, igual que hoy.

**Activa**, de arriba hacia abajo:
1. **Franja de estado:** `Activa · llama-server b<build> · <aceleración> · <origen> · <modelo> · cada <N> min`, con los botones **Cambiar** (va a Instalados › Programas) y **Desactivar**.
2. **Métricas:** temas, notas, última corrida y espacio, como hoy.
3. **Procesar:** procesar ahora o cancelar, y el intervalo. Es el único selector de intervalo con la memoria activa. **Desactivar** se mueve de esta tarjeta a la franja de estado.
4. **Espacio:** tope y vaciar, como hoy.
5. **Proyectos** y **Temas:** como hoy.
6. **Avanzado** (plegado): flags, resultados de la calibración, «Volver a lo calibrado» y «Calibrar de nuevo». Se quitan el campo de la ruta de `llama-server` y la línea del modelo, que ya están en la franja.

El aviso de desactivación automática (`disabled_now`) queda arriba, como hoy.

## Prerrequisito

Del paso 01: `SessionsStatus.Engine{Path, Build, Accel, Origin}`, y `LlamaServer.Accel` y `.Origin` en `plan.found`.

## Tareas

- [x] Agregar la franja de estado y mover **Desactivar** de la tarjeta Procesar a la franja.
- [x] Rehacer la tarjeta de activación como 3 pasos, con el porqué de la recomendación y el enlace a Instalados.
- [x] Avanzado: quitar `serverText`, el input `#server`, su botón y la línea del modelo. `SessionsSetServer` deja de usarse en esta vista.
- [x] Revisar las dos pestañas de Memorias (archivos y sesiones) para que el orden sea parejo: métricas → acción principal → espacio → proyectos.
- [x] Docs: [instalador.md](../../docs/instalador.md) › Memoria de sesiones. Actualizar «Avanzado edita…»: la ruta de `llama-server` ya no se edita ahí, se cambia desde Instalados.

## Aceptación y verificación

- `npm run check` y `npm run build`.
- Manual:
  - activa, se ve el motor sin abrir Avanzado;
  - hay un solo selector de intervalo;
  - «Cambiar» abre Instalados › Programas;
  - sin activar, la opción preseleccionada dice por qué.

## Resultado de la aplicación (2026-12-05)

- `views/Sessions.svelte`:
  - activación en 3 pasos con «Recomendado» y su porqué, y un enlace a Instalados;
  - franja de estado con `engineLabel`, ruta, origen, **Cambiar** y **Desactivar**;
  - Procesar sin Desactivar y con el único selector de intervalo;
  - Avanzado solo con flags, al final, después de proyectos y temas.
- El orden de la subpestaña de archivos ya era métricas → acción → espacio → proyectos, así que no se tocó.
- Checks: `npm run check` y `npm run build` ok.
- Pendiente, a cargo del usuario: revisar la ventana real.

Docs: instalador. Sesiones activa muestra la franja con el motor en uso (`SessionsStatus.engine`). El `llama-server` ya no se edita en Avanzado.
