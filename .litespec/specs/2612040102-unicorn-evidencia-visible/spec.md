# Unicorn · Evidencia visible con presupuesto limitado

Estado del cambio: **ready**. Explore confirmado el 2026-12-04. El usuario pidió especificar los puntos de la revisión de búsqueda, descarte y síntesis web, con hallazgos y detalle suficiente para que otro modelo los implemente. Autorización actual: preparar el LiteSpec. Implementación y archivo pendientes de autorización. Las variantes técnicas abajo son propuestas de diseño sujetas a la comparación del paso 05.

## Resultado y límites

Una búsqueda acertada debe entregar la línea o frase que permite contestar, con la condición necesaria para interpretarla. Encontrar su archivo, devolver un rango o mencionar el mismo tema son resultados distintos. La unidad de éxito es el texto que llega al agente en la primera respuesta.

- **extend**, compatibilidad **required** para comandos públicos, flags, formato de ubicaciones, anclas, etapas y configuración. Se puede cambiar qué texto entra, manteniendo texto original, orden de lectura dentro del extracto y resultados deterministas con las mismas entradas. Toda nueva salida al agente en inglés.
- Mantener BM25F, bonos, modelos, daemon, fórmula de estimación de tokens y defaults locales de 800 de contenido / 1.100 totales, web de 600 de contenido y tope de 300 bloques vectorizados. Evaluar primero cambios de selección y representación. Sin nuevos procesos, flags ni formatos persistentes.
- El bench histórico de Blink informa 5/9 → 7/9 hechos web en cuatro páginas. En código mide rango/archivo. Son antecedentes, no la línea base de estos cambios. Ver [medición de Blink](../../docs/bench-dev/blink.md).
- El [cambio multilingüe archivado](../../archived/2612040021-unicorn-multilingue/spec.md) es la base de implementación. Reutilizar ICU4X para palabras de escrituras sin espacios, `fold` para comparación y el índice esquema 6 si se usa índice. Para oraciones sigue vigente `distill/text.rs::sentences`; la variante multilingüe de oraciones se retiró tras la [medición](../../docs/bench-dev/multilingue.md). Conservar los textos originales al seleccionar, presentar y comprobar evidencia.

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| 00 | [Base reproducible de evidencia visible](00-base-visible.md) | — | pending |
| 01 | [Extracto local útil bajo presión de espacio](01-extracto-local.md) | 00 | pending |
| 02 | [Definición exacta protegida del descarte](02-definicion-exacta.md) | 01 | pending |
| 03 | [Ventanas web y cobertura de secciones](03-ventanas-web.md) | 00 | pending |
| 04 | [Bloque web y condición que lo explica](04-contexto-web.md) | 03 | pending |
| 05 | [Comparación final y documentación](05-verificacion.md) | 01, 02, 03, 04 | pending |

Aceptación global: aplicar el oráculo del paso 00 a la salida real, demostrar cada caso objetivo, verificar controles y límites y dejar trazabilidad de la decisión por variante. Una ganancia agregada no oculta la pérdida de una definición, condición o cifra en otro caso. Si una variante falla, registrar el ejemplo y ajustar o descartar la variante antes de dar por logrado el resultado.

Siguiente acción tras autorización: comenzar por 00 sobre el árbol efectivo. A la fecha de la propuesta se verificaron rutas y comportamiento por lectura. No hay medición nueva ni pasos de implementación ejecutados.
