# 01 · Conservar el historial completo

**Resultado.** Ninguna línea se oculta ni se borra por parecerse a otra. `recall` y el Manager muestran la evolución de un tema sin opciones especiales. Sin requisitos previos. Rutas relativas a `crates/unicorn-core/src/memory/sessions/`.

## Tareas

- [ ] Eliminar el reemplazo por coseno de `topics::add_lines` y todo lo que depende de él: constante `REPLACE`, columna `replaced_by`, campos `replaced`, evento `Worked`, contadores, filtros y el primer escalón de `topics::cleanup`. Mantener la afinidad Blink y etiquetas de `topics::save`, el tope de espacio y la prioridad restante entre temas. Revisar `topics.rs`, `store.rs`, `edit.rs`, `recall.rs`, `eval.rs` y sus consumidores.
- [ ] Retirar `--history` de `crates/unicorn-cli/src/recall.rs` y los parámetros que solo distinguían reemplazos. Adaptar `crates/unicorn-cli/src/memory.rs`, `installer/sessions_topics.go`, bindings y `installer/frontend/src/` sin campos inertes, tachados ni ayudas obsoletas. Corregir los comentarios que llaman vigente a la línea más nueva.
- [ ] En `recall::start_line`, buscar marcas de pendiente solo en la nota con fecha más reciente de cada tema. Si ninguna tiene fecha, usar la última guardada. Sin este cambio, un pendiente ya resuelto se avisaría siempre, porque el reemplazo era lo único que lo retiraba. `topics::has_floor` conserva su criterio actual.
- [ ] Subir la versión del esquema en `store.rs`. Sin migración, detección de columnas viejas ni valores de relleno. No tocar el esquema de archivos. Este paso y el 02 completan el mismo esquema nuevo; cada uno sube la versión si cambia tablas.
- [ ] Impedir que una consulta descarte la base. `open_sessions` delega hoy en `Store::open`, que borra una base de otra versión. Las lecturas usan la vía de solo lectura de `../db.rs`. Solo la corrida y las escrituras explícitas inicializan.
- [ ] Al descartar una base de otra versión, vaciar también el registro `run::EVENTS` y sus lotes con `batch::forget`, como hace `run::forget_all`. Así un evento viejo no suma interés a un tema nuevo con el mismo ID. Sin identificador de generación.
- [ ] Actualizar `.litespec/docs/memoria.md`, `estado.md` y `cli.md`: inicio desde cero, exclusiones que hay que redefinir, limpieza, aviso de pendientes y consulta ordinaria de la evolución de un tema.

## Verificación requerida

- [ ] Insertar «Se implementó la caché» el 2 y el 9 y «Se descartó» el 4, con vectores idénticos y en orden de ingesta inverso. Consultar por tema, con y sin filtro de fechas. Las tres líneas son recuperables. Repetir sin fecha: se muestra como desconocida y queda fuera de `--since` y `--until`, igual que hoy.
- [ ] Tema con un pendiente en una nota vieja y una nota posterior sin marcas: no se avisa al iniciar y `recall` sigue mostrando ambas. Con el pendiente en la nota más reciente, se avisa.
- [ ] Base de versión anterior: `recall`, `sessions-list` y `sessions-topic` no la modifican ni la borran. La siguiente corrida empieza de cero, no importa registros y descarta los eventos pendientes. `relations.db` queda intacta.
- [ ] Edición, olvido y limpieza siguen funcionando. `--history` y los campos retirados no aparecen en ayuda, respuestas, interfaz ni evaluaciones.

**Continuación.** Sin ejecutar. Empezar por las pruebas actuales que esperan sustitución por coseno.
