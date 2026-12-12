# 02 · Reconocer un mensaje ya procesado antes de extraer

**Resultado.** Un mensaje con identidad demostrada llega a Gemma una sola vez, aunque su fuente se reescriba o aparezca copiado en otra. La copia suma procedencia, no notas ni interés. Requiere el esquema sin reemplazos de 01. Rutas relativas a `crates/unicorn-core/src/memory/sessions/`.

## Regla de identidad

Se aplica a cada intervención tal como la guarda el cliente, después de limpiar y censurar, y antes de unir respuestas y de recortar.

| Evidencia | Resultado |
|---|---|
| Mismo proyecto, proveedor, sesión original e ID de mensaje, y misma huella de contenido | Copia. Se omite y se registra su procedencia. |
| Mismo ID con otra huella | Contenido nuevo. Se procesa completo y conserva el ID común. |
| Sin ID, misma fuente, rol, fecha, huella y número de aparición | Relectura. Se omite. |
| Sin ID, pero con un vínculo registrado por el cliente entre dos sesiones, y coinciden rol, huella y número de aparición | Copia. |
| Dos clientes o perfiles con igual texto y sin vínculo | Conservar ambos. |
| Solo parecido, nombre de archivo, ruta o fecha cercana | Conservar ambos. |

El número de aparición distingue dos mensajes idénticos de una misma fuente, también cuando la censura los iguala. Un ID corto solo vale dentro de su sesión original.

## Tareas

- [x] Relevar qué ofrece cada uno de los diez lectores actuales: ID de sesión, ID de mensaje, sesión de origen al bifurcar o reanudar, y si el ID sobrevive a la copia. Registrar la tabla en `.litespec/docs/memoria.md` con su evidencia, documentada o sintética. Sin ID demostrado, aplicar la fila «sin ID». No abrir chats personales para completarla.
- [x] Añadir a `transcript::Message` la sesión original y las identidades de las intervenciones que contiene. `transcript::push` puede seguir uniendo respuestas, pero acumula sus identidades. Implementar la regla como función pura del core.
- [x] Reemplazar `ready::session_id` por el ID real que entrega cada lector: carpeta de sesión en Copilot y Antigravity, `sessionId` del manifiesto o carpeta en MiniMax y la parte posterior a `#` en OpenCode.
- [x] Guardar en la base mensajes conocidos, sus apariciones (fuente, agente, sesión, offset, fecha) y el bloque del que salió cada nota. Sustituyen a `seen`. Una nota se atribuye a su bloque, no a un mensaje concreto. Persistir identificadores y huellas del texto censurado; nunca texto crudo ni secretos.
- [x] Filtrar en dos momentos con la misma función: al armar `News` y justo antes de extraer cada bloque en `round::block`, porque dos fuentes de la misma corrida pueden traer la misma copia. Si no queda nada nuevo, registrar procedencias y avance sin llamar a Gemma ni crear notas o eventos.
- [x] Persistir que una fuente está en relectura hasta terminarla. Mientras tanto se lee desde 0 y se filtra lo conocido. Una fuente en espera o con bloques pendientes no pierde esa marca.
- [x] Resolver el proyecto por intercambio en lugar de usar el primer mensaje. Separar antes de unir respuestas y de formar bloques. Omitir solo los intercambios excluidos o sin proyecto y procesar los demás.
- [x] Dar a la nota la primera fecha conocida de su bloque. Si un mensaje del usuario no tiene fecha y su respuesta sí, vale la de la respuesta. Sin ninguna, queda desconocida. Nunca usar la hora del análisis ni la del archivo.
- [x] Confirmar en la transacción de `round::commit_block` notas, mensajes, procedencias y avance. Al olvidar una nota o tema, sus mensajes siguen siendo conocidos para que no reaparezcan por otra copia. Una corrección manual nunca se sobrescribe al releer.
- [x] Documentar la regla, sus límites y la procedencia en `.litespec/docs/memoria.md`.

## Verificación requerida

- [x] Convertir en prueba cada defecto del punto de partida. En particular: fuente reescrita que pasa dos corridas en espera, relectura interrumpida con bloques pendientes, mensaje con secreto, mensaje recortado y respuesta que crece después de procesada. Cada caso envía a Gemma solo lo nuevo, contando llamadas con el servidor simulado.
- [x] Dos fuentes con tres mensajes comunes con ID y una continuación distinta cada una, en la misma corrida y en corridas separadas, en ambos órdenes. Los comunes se extraen una vez y conservan dos procedencias. Se conservan ambas continuaciones.
- [x] Igual texto con IDs distintos, sin ID en dos clientes y repetido dos veces sin fecha en una fuente. Se conserva todo. Mismo ID con contenido cambiado: se recoge la novedad.
- [x] Dos sesiones de Copilot, MiniMax, Antigravity y OpenCode quedan con IDs distintos y suman interés por separado.
- [x] Una fuente con dos proyectos, el primero excluido: solo se procesa el segundo y el avance cubre ambos.
- [x] Pregunta sin fecha con respuesta fechada, y bloque sin ninguna fecha. La primera entra en `--since`; la segunda figura como desconocida.
- [x] Un fallo al guardar revierte notas, mensajes, procedencias y avance. Olvidar una nota y encontrar otra copia no la recrea.

**Decisiones.** Cada contenido de un mismo ID es un mensaje conocido aparte, así releer una versión no reprocesa la otra. El bloque de una nota se identifica con el primer mensaje que se extrajo, que no está en ningún otro: no hace falta una tabla de bloques. El vínculo también acepta el mismo ID en dos sesiones de un agente.

**Evidencia.** `identity.rs`, `run/tests.rs` y `run/tests/copies.rs` cuentan lo que llega al modelo simulado. Los formatos salen de documentación e informes públicos y ejemplos armados; no se abrieron chats personales. Límites en `.litespec/docs/memoria.md`.
