# Unicorn · Búsqueda, contexto y memoria

Estado del cambio: **done**. Explore confirmado. El usuario aprueba el enfoque y autoriza la actualización documental («perfecto actualiza todo») y el complemento del paso 02 («Sí, todas»).

**Resultado.** Los README en inglés y español, AGENTS.md y la documentación viva describen en presente la búsqueda, la selección extractiva y las dos memorias. El lector distingue el ranking con Blink, la generación local de notas con Gemma y la respuesta de un proveedor web opcional.

**Continuidad.** `replace` para la presentación del producto y `extend` para los ejemplos de memoria. Compatibilidad `required` con los comandos, la configuración, las marcas de salida en inglés y los enlaces a la documentación técnica.

| Paso | Requiere | Estado |
|---|---|---|
| 01 · [Descripción y verificación](#descripción-y-verificación) | — | done |
| 02 · [Complemento](#complemento) | 01 | done |

## Descripción y verificación

- [x] Alinear ambas portadas, el ejemplo de `recall`, la pantalla de memorias y la regla editorial de AGENTS.md.
- [x] Alinear índice, memorias, fuentes, reducción y estado con el código. Enlazar la referencia de la CLI y del Manager.
- [x] Comprobar paridad entre idiomas, enlaces y anclas, formato del diff y correspondencia con `memory/suggest.rs`, `memory/sessions/`, `run/web/online.rs` e `installer/llama.json`.

**Aceptación.** Una búsqueda puede sugerir archivos automáticamente. Una consulta con `unicorn recall "tema"` recupera notas guardadas sin ejecutar Gemma. El catálogo identifica el modelo de sesiones y la documentación distingue las mediciones pendientes de las capacidades disponibles.

**Verificación documental.** Los dos README contienen los modelos, las marcas de salida y el ejemplo de consulta acordados. Los 73 enlaces y anclas locales de los diez documentos editados resuelven. El catálogo de modelos, las etiquetas de la interfaz del Manager y los puntos de entrada en Rust coinciden con los textos. `git diff --check` pasa.

Docs: índice, memorias, CLI, fuentes, reducción y estado. La búsqueda sugiere rutas por uso conjunto. Gemma redacta las notas localmente en segundo plano. `recall` recupera notas guardadas.

## Complemento

- [x] README (en y es): tabla de uso completa, `recall` con `--project`/`--all`, `[memory]` y `[sessions]` en el TOML, lo que escribe el Manager para la memoria de sesiones, matcher completo del hook manual, línea de inicio de sesión, filtro de secretos y `vX.Y.Z` en los ejemplos.
- [x] AGENTS e índice: bajada de las tres fuentes, el porqué (menos tokens y turnos), qué usa LLM y qué no, recorrido y pendientes de modelos.
- [x] Notas vivas: la regla de red en `fuentes.md`, la privacidad de la memoria de archivos y `redact.rs` en `memoria.md`, y las frases en pasado de `cli`, `semantica`, `busqueda`, `hook`, `reduccion` y `benchmarks` en presente.
- [x] Manager: la pestaña Memorias sin la etiqueta «Próx.».

**Aceptación.** Ningún documento vivo describe historia; la red, la privacidad y el filtro de secretos están dichos como reglas; `npm run check` y `npm run build` pasan.

**Verificación.** `npm run check` (0 errores) y `npm run build` pasan; los enlaces locales de README, AGENTS, docs y spec resuelven; `git diff --check` pasa; los dos README tienen la misma estructura (236 líneas).

Docs: README (en y es), AGENTS, índice, memorias, fuentes, CLI, semántica, búsqueda, hook, reducción y benchmarks; son el objeto del cambio. Manager: pestaña Memorias sin «Próx.» en la barra y en el Resumen.

## Cierre

Verificado (pasos 01 y 02) y archivo autorizado por el usuario («archiva, no hagas commit»). Archivado el 2026-12-05 17:04, sin commit.
