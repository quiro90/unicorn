# 05 · Administrador

Estado: done · Requiere: 04 · Prueba a mano excluida del cierre (usuario, 2026-12-04)

## Resultado

Con instalación detectada, la ventana abre el administrador del template con navegación lateral **Resumen, Agentes, Servicios API, Estadísticas, Memorias, Modelos, Configuración**, con datos reales y cambios aplicados por el servicio. Lo que todavía no existe se ve gris e inactivo.

## Pantallas

- **Resumen:** métricas reales de `Stats()` (consultas, tiempo medio, agentes, servicios), estado (CLI con versión, modelos, búsqueda web), accesos rápidos a PATH y acceso directo. Gráfico "por día": gris con "Próximamente".
- **Agentes:** mismas tarjetas del asistente; "Aplicar cambios" llama `Apply` (modificación: lo desmarcado se quita); "Descartar cambios".
- **Servicios API:** mismas filas; "Editar"/"Quitar clave" en modal; "Aplicar cambios" → `Apply`. Nunca se muestra una clave guardada (solo "Configurada").
- **Estadísticas:** tarjetas de totales, histograma de latencia, tokens evitados vs. entregados, % de caché y tabla por proyecto. "Actividad por día" y "por agente": grises. Sin `stats.json`: estado vacío explicando que se llena al usar unicorn.
- **Memorias:** la pantalla "En diseño" del template, entera gris, ítem de navegación con "Próx.".
- **Modelos:** los dos Blink con tamaño, carpeta y estado de `Diagnostics()`; "Revisar modelos" → `VerifyModels` con progreso.
- **Configuración:** rutas, idioma (escribe `[ui] language` vía `Apply`), PATH, acceso directo (`SetShortcut`), "Reaplicar instalación" → `Reapply`, "Diagnóstico" (modal con `Diagnostics()`), **Mantenimiento gris** (verificar/actualizar/avisos de versión deshabilitados con "Próximamente") y "Desinstalar Unicorn" con modal de confirmación (no por defecto) → `Uninstall`.
- Sin banner de "Nueva versión disponible" ni botón de demo del template.

## Tareas

- [x] Layout con barra lateral (navegable con flechas; Ctrl+1…7 como atajo) y migas.
- [x] Las siete pantallas sobre los componentes del paso 04.
- [x] Estados grises: `aria-disabled`, sin foco en acciones inactivas, tag "Próximamente"/"Soon".
- [x] Refrescar `State()`/`Stats()` al entrar a cada pantalla y después de cada operación.

## Aceptación

- Requerido (manual, Windows): desde la copia en `~/.unicorn/bin`, cambiar solo un proveedor → solo cambia su clave en el almacén y el registro; desmarcar un agente → se quitan su skill y hook; desinstalar → `~/.unicorn`, PATH, skills, hooks, claves y acceso directo desaparecen.
- Requerido: con el `stats.json` real del usuario, los números de Estadísticas coinciden con `unicorn stats`.
- Requerido: `npm run check` sin errores.

## Verificación

- Siete secciones con datos de `State`/`Stats`/`Diagnostics`; Memorias, actualizaciones y gráficos por día/agente en gris (`soon-box`, sin foco). Ctrl+1…7, flechas en la barra lateral, tema oscuro y desinstalación con confirmación revisados en la vista previa simulada.
- Pendiente (requerido, usuario): modificar desde la copia, cambiar un proveedor, desmarcar un agente, desinstalar; comparar Estadísticas con `unicorn stats`.

Docs: instalador.md — secciones del administrador y lo que queda en gris.

## Continuación

Archivado sin la prueba a mano (usuario, 2026-12-04); un problema que aparezca va a un spec nuevo.
