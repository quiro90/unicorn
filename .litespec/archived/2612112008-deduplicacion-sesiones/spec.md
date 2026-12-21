# Memoria de sesiones sin copias del mismo acontecimiento

Estado `done` · Explore confirmado · Cerrada el 12 de diciembre de 2026

## Acuerdo y alcance

Reconocer un mensaje ya procesado **antes de extraer** y ofrecer una revisión manual de las aportaciones repetidas que ya están guardadas. Mantener la recolección incremental y la extracción de conversaciones. Blink agrupa por tema; nunca decide si algo es una copia. La evidencia determinista de origen y contenido lo decide. Ante la duda se conserva todo. Sin inferencias adicionales de Gemma.

Retirar el reemplazo por similitud y sus dependencias. Una propuesta, una decisión, una reversión y una reapertura son historia consultable, incluso si repiten texto o carecen de fecha. Quien usa `recall` interpreta la secuencia. Quedan fuera inferir vigencia, cerrar pendientes, resolver contradicciones, modificar el presupuesto de espacio y cambiar la memoria de archivos.

En el Manager, «Analizar duplicados» junto a «Procesar ahora», dentro de «Procesar». Mientras analiza, ambas acciones bloqueadas. Al terminar, resumen clicable debajo, detalle en ventana emergente con selección de grupos y «Aplicar combinación» explícito. Analizar y cerrar conservan la base intacta.

**Decisiones de la revisión.**

- La identidad se decide por mensaje y antes de Gemma. Dos extracciones del mismo mensaje rara vez dan el mismo texto, así que comparar notas al guardar no detectaría la copia y ya habría gastado la inferencia.
- El análisis manual distingue grupos *comprobados*, preseleccionados, y *posibles*, desmarcados. Un grupo posible tiene el mismo texto normalizado sin vínculo demostrable. Combinarlo conserva todas las fechas y orígenes. La similitud no propone grupos.
- El aviso de pendientes al iniciar sesión mira solo la nota más reciente de cada tema. No oculta nada en `recall`.

**Autorización.** Implementación autorizada por el usuario (pasos 01–04 y spec de fuentes). Archivo autorizado el 2026-12-12 («puedes archivar»), después de probar la versión compilada.

## Continuidad

`replace` · `breaking-approved` para el esquema de memoria de sesiones. Se retira el mecanismo de reemplazo y, con él, `recall --history`, que pierde su única función. Un único esquema nuevo desde cero, sin migración, importación de la base previa, lectores de versiones antiguas, adaptadores, alias ni rutas alternativas de compatibilidad. Se conservan para los datos nuevos la consulta normal, fechas, edición, exclusión, olvido y procesamiento. La memoria de archivos y los ficheros de los agentes quedan intactos.

La base anterior queda fuera. Sus notas, correcciones, exclusiones, marcas de lectura y estadísticas no pasan al esquema nuevo. El procesamiento normal puede volver a encontrar conversaciones aún presentes en los clientes y habrá que volver a definir exclusiones. El análisis manual nunca reconstruye memoria desde los chats. Ninguna consulta ni vista previa puede reinicializar la base.

## Arquitectura y calidad

Aplicar SOLID y la arquitectura del repositorio en todos los pasos y en la [ampliación de fuentes](../2612112009-fuentes-sesiones/spec.md).

- Dos reglas con responsabilidades separadas, ambas en `unicorn-core` y comprobables en memoria, sin SQLite. La **identidad de mensaje** (paso 02) decide qué se procesa. La **agrupación de aportaciones** (paso 03) decide qué se propone y se reutiliza al analizar y al revalidar. Ninguna usa vectores ni umbrales.
- El core decide y conserva las invariantes. La CLI valida argumentos y traduce a JSON. Go invoca la CLI y Svelte presenta resultados y selección. Ninguna capa externa reimplementa decisiones, consultas o conteos. Inyectar dependencias externas con los patrones de prueba existentes.
- Revisar funciones y contratos existentes antes de añadir otros. Extraer lo común ante una necesidad concreta. Evitar abstracciones preventivas, servicios o configuración sin uso real. Retirar código, pruebas, comentarios, flags y traducciones obsoletos en el paso que los sustituye.
- Añadir un lector no modifica las reglas. Comprobarlo en la revisión del cambio.

## Punto de partida

Rutas relativas a `crates/unicorn-core/src/memory/sessions/`. Defectos hallados al leer el código, sin reproducir todavía:

| Dónde | Defecto actual |
|---|---|
| `ready::News::waiting_row` y `ready::news` | Una fuente reescrita que aún no está lista guarda offset 0 con la huella nueva. La corrida siguiente ya no la trata como relectura, no filtra lo visto y reprocesa todo. Ocurre también al quedar bloques pendientes. |
| `ready::fresh` y `round::commit_block` | La lectura busca la huella del texto sin censurar y la escritura registra la del censurado. |
| `block::split` | Recorta mensajes enormes antes de que `commit_block` calcule su huella. |
| `transcript::push` | Une respuestas consecutivas, por lo que la huella depende de dónde empezó la lectura. |
| `store` (`seen`) | Sin fecha, dos mensajes idénticos de una fuente son uno solo. |
| `ready::session_id` | Usa el nombre del archivo. Copilot queda como `events`, MiniMax como `messages`, Antigravity como `transcript` y OpenCode como `opencode`, lo que además mezcla sus eventos de interés. |
| `ready::project_of` | Solo mira el primer mensaje. Mezcla proyectos y, si el primero está excluido, descarta los demás. |

Ningún lector conserva hoy un identificador de mensaje. `topics::add_lines` oculta líneas por similitud.

## Aceptación global

Un mensaje copiado con identidad demostrada se extrae una sola vez y conserva todas sus procedencias. Dos «Se implementó la caché» del 2 y del 9, con «Se descartó» el 4, quedan recuperables sin opciones especiales. Una relectura de cualquier fuente reescrita solo procesa lo nuevo. Sobre una base ya poblada, la persona revisa y combina solo los grupos que elige, sin perder textos únicos, fechas ni orígenes, ni alterar el avance de lectura. Sin acción explícita, una coincidencia textual exacta sin vínculo se conserva.

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| 01 | [Historial completo, sin reemplazo por similitud](01-historial.md) | Ninguno | done |
| 02 | [Identidad por mensaje antes de extraer](02-identidad.md) | 01 | done |
| 03 | [Análisis de notas guardadas y combinación](03-analisis.md) | 02 | done |
| 04 | [Acciones, resumen y detalle en «Procesar»](04-procesar.md) | 03 | done |

La ampliación de fuentes requiere 01 y 02, no 03 ni 04.

## Verificación y pendientes

Antes de cerrar, ejecutar las verificaciones Rust, Go y frontend de [AGENTS.md](../../../AGENTS.md) y revisar las reglas únicas según «Arquitectura y calidad». Usar `UNICORN_HOME` temporal, credenciales simuladas y datos sintéticos. No descargar ni operar sobre memoria o chats personales sin autorización. Registrar por separado la revisión visual.

Pendiente de medir, comparando con el procesamiento actual:

- mensajes copiados omitidos y no detectados, e inferencias evitadas;
- tiempo, CPU, memoria y espacio adicional;
- cuánto llenan las líneas casi iguales las cinco que `recall` muestra por tema;
- temas completos borrados por limpieza, ahora que no existe el escalón previo de líneas reemplazadas.

Si alguna de las dos últimas mediciones empeora la recuperación, presentar opciones antes de cambiar el comportamiento. Ninguna medición realizada: quedan como pendientes en [memoria.md](../../docs/memoria.md#mejoras-posibles).

## Cierre

**Resultado.** Los cuatro pasos están implementados. En la revisión final se corrigió lo siguiente:

- la marca «sin verificar» se perdía al combinar juntos un grupo comprobado y uno posible del mismo texto;
- la limpieza podía borrar todos los temas por el tamaño del registro de mensajes, que ahora no cuenta para el tope. El archivo puede pasarlo con muchísimas conversaciones;
- `recall` leía los orígenes combinados una vez por tema y ahora los lee una sola vez;
- los orígenes de una línea y la regla «sin verificar» pasaron a `lines.rs`, sin dependencia entre `topics.rs` y `duplicates.rs`.

**Verificación (2026-12-12, Windows).** Formato, `clippy` y pruebas de Rust, Go y frontend, sin fallos, sobre el árbol que incluye la ampliación de fuentes. No se ejecutó `npm ci` ni se probó en Linux o macOS.

**Documentación.** Actualizada en `.litespec/docs/`: `memoria.md`, `estado.md`, `cli.md` e `instalador.md`.

**Mejoras posibles, sin hacer.** Dividir `ready::classify`, mostrar en el resumen de la corrida las copias omitidas y avisar en el Manager que el análisis quedó viejo después de editar o borrar un tema.
