# 03 · Revisar la memoria guardada y combinar una selección

**Resultado.** La CLI entrega una propuesta sin modificar la base y aplica únicamente los grupos elegidos. Requiere de 02 el bloque de cada nota, los mensajes de cada bloque y sus procedencias.

## Regla de agrupación

Se comparan líneas de un mismo tema con igual texto normalizado: espacios, mayúsculas y puntuación final. Una cifra, negación o plataforma distinta cambia el texto y separa los grupos.

| Categoría | Condición | Selección inicial |
|---|---|---|
| Comprobada | Las líneas salen del mismo bloque, o de bloques con el mismo conjunto de intervenciones originales | Marcada |
| Posible | Mismo texto sin ese vínculo, aunque difieran fecha, sesión o agente | Desmarcada |

La identidad de 02 evita la mayoría de las copias antes de extraer. Las comprobadas cubren repeticiones de Gemma dentro de un bloque y reprocesos del mismo contenido; las posibles quedan a criterio de la persona. Líneas iguales en temas distintos no se proponen. Si un texto tiene pares de ambas categorías, se ofrecen como grupos separados y una línea pertenece a uno solo: primero se forman los comprobados y sus representantes pueden integrar uno posible.

## Tareas

- [x] Implementar la regla como función pura en `crates/unicorn-core/src/memory/sessions/` y usarla al analizar y al revalidar. Acotar por tema y texto normalizado, sin comparar todos contra todos.
- [x] Añadir a `crates/unicorn-cli/src/memory.rs` dos operaciones JSON, análisis y combinación, con el patrón de `SessionsTopic` y `SessionsEdit`. Analizar solo proyectos incluidos, dentro de una transacción de lectura y **sin tomar `sessions.lock`**. Tomarlo haría pasar el análisis por una corrida, y «Cancelar» lo terminaría.
- [x] Ampliar la apertura de solo lectura de `crates/unicorn-core/src/memory/db.rs` para distinguir base ausente, otra versión y fallo de acceso. Hoy `open_existing` devuelve `None` en los tres casos. Ausente o vacía da un resumen vacío; los otros dos se informan como error.
- [x] Devolver notas examinadas, grupos por categoría y líneas redundantes, que son el tamaño de cada grupo menos uno. Por grupo: proyecto, tema, texto de cada línea, fechas, agentes, sesiones, categoría, motivo, resultado previsto y una huella estable de sus integrantes y contenido. No truncar grupos ni registrar textos.
- [x] Combinar recibe solo las huellas elegidas, sin textos. Rechazar durante una corrida con el control de `not_while_processing`. La garantía real es una transacción `Immediate` que recalcula los grupos y exige que cada huella siga existiendo. Si alguna cambió o desapareció, revertir todo y pedir otro análisis. No incorporar grupos nuevos. Si la selección supera el límite de argumentos del sistema, rechazarla con un mensaje claro, sin dividirla.
- [x] Dejar una sola línea, la de fecha conocida más antigua y, en empate, la de menor ID. Conservar en ella cada aparición con fecha, agente y sesión. Mantener «no verificado» si lo tenía cualquiera de las copias. Borrar una nota que quede sin líneas. Actualizar vectores del tema sin recalcular embeddings de líneas que no cambiaron.
- [x] Mostrar en `recall` y `sessions-topic` todas las fechas de una línea combinada. `--since` y `--until` la incluyen si alguna aparición cae en el período. Se ordena por la aparición más reciente dentro del período.
- [x] Combinar no crea eventos de interés, no altera avance ni mensajes conocidos, y no cambia estados ni decisiones.
- [x] Documentar operaciones, categorías, límites y garantías en `.litespec/docs/memoria.md` y `cli.md`.

## Verificación requerida

- [x] Un grupo comprobado de tres líneas y uno posible de dos, más una idea única en la misma nota. Esperar dos grupos y tres líneas redundantes. Aplicar solo el primero: queda una línea con tres apariciones, el posible y la idea única siguen intactos y un nuevo análisis ofrece solo el posible.
- [x] «Se implementó la caché» del 2 y del 9, con «Se descartó» el 4: grupo posible, desmarcado. Al combinarlo, `recall` muestra ambas fechas, la reversión sigue separada y `--since` del 9 la encuentra.
- [x] No agrupar textos que difieren en cifra, negación o plataforma, ni vectores idénticos con textos distintos. El resultado no depende del orden de ingesta ni de selección.
- [x] Analizar dos veces sin cambios en la base. Repetir con base ausente, vacía, de otra versión, ocupada, dañada y con proyecto excluido.
- [x] Selección vacía, repetida o inventada, edición entre análisis y combinación, fallo a mitad, doble envío y corrida simultánea. Ninguno deja cambios parciales.

**Decisiones.** Con la identidad de 02 un mensaje está en un solo bloque, así que dos bloques nunca tienen las mismas intervenciones: «comprobada» es «del mismo bloque». El signo de pregunta final no se ignora, porque cambia lo que se dice. El límite de argumentos lo controla el Manager (1.500 grupos).

**Evidencia.** `duplicates.rs`, `recall.rs`, `db.rs` y `duplicates_are_analyzed_without_writing_and_only_the_chosen_ones_combine` en `unicorn-cli/tests/cli.rs`.
