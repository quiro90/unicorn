# 03 · Ciclo del proceso: exploración, bloques, lotes y modelo

**Recorrido actual.** `unicorn memory explore` (memoria de archivos) es un proceso aparte con prioridad baja, lanzado por el Manager, con lock por PID y guardado en lotes cortos. El prototipo del paso 00 ya tiene:
- el cliente de chat (`llm.rs`);
- el lanzador de `llama-server` (`server.rs`);
- la extracción en Markdown (`extract.rs`);
- el acortado con `distill`.

**Qué es.** `unicorn memory sessions` (oculto, lo lanza la tarea programada del paso 06). Es un proceso **corto**: verifica, explora, procesa si hace falta y sale. No queda nada residente; el modelo solo está en RAM mientras hay bloques.

## Orden de una corrida

1. [ ] **Verificar antes de todo:** la memoria está activada (`[sessions] enabled`), `llama-server` (`server`) y el modelo (`model`) existen. Si algo falta, se guarda el motivo en `state` (lo muestra el Manager), no se borran datos y se sale sin error. El sha256 del modelo se controla al descargarlo, no en cada corrida.
2. [ ] **Exploración liviana:** por historial, comparar tamaño, fecha y `head_hash` con `sources`. Si nada cambió, se sale (objetivo: milisegundos).
3. [ ] **Bloques listos.** Hay mensajes nuevos y además se cumple una de estas condiciones:
   - la sesión lleva **10 minutos** sin actividad;
   - hay **≥ 6.000 palabras** pendientes (solo los bloques completos);
   - lo pendiente tiene **más de 4 horas**, como red de seguridad para sesiones que nunca quedan quietas.
4. [ ] **Lote:** bloques ordenados por fecha (recientes primero). El modelo se levanta una vez y se procesan hasta **20 bloques o 30 minutos** (`max_blocks`, `max_minutes`). Lo que no entra queda para la próxima corrida.
5. [ ] **Modelo:** `llama-server` en `127.0.0.1` con puerto libre, una conversación (`-np 1`), contexto de 16K y prioridad baja. Lleva los flags guardados por la calibración del Manager (`[sessions] args`). Espera `/health` y se cierra al terminar el lote, ante un error o al cancelar.
6. [ ] **Por bloque:**
   1. acortar las respuestas largas de la IA con `distill`;
   2. pedir la memoria en Markdown;
   3. leerla y controlar lo que va entre comillas invertidas;
   4. guardar en una transacción (paso 04) y avanzar el offset.

   Un error deja el bloque para la próxima corrida. Dos bloques fallidos seguidos cortan el lote, porque es probable que el servidor se haya caído.

## Recursos y convivencia

- [x] Un solo proceso a la vez (`sessions.lock` con el PID; un PID muerto se descarta). Si ya hay uno corriendo, la nueva corrida sale.
- [x] Prioridad baja de la corrida y de `llama-server` (`BELOW_NORMAL_PRIORITY_CLASS` en Windows, `nice` en Linux y macOS). Windows le da el procesador primero a lo que usa la persona.
- [x] **RAM:** si la memoria libre no alcanza para el archivo del modelo más 1 GB de margen, esta corrida no procesa.
- [x] **Batería:** con menos del 30 %, desconectado, no se procesa (Windows y Linux; en macOS no se controla).
- [x] Ninguna búsqueda de Unicorn espera por este proceso ni lo lanza.

Los proveedores remotos quedan fuera de este cambio hasta decidirlos.

## Pruebas

Con un servidor falso en `127.0.0.1`:
- la verificación desactiva sin borrar;
- una corrida sin cambios sale sin lanzar nada;
- las reglas de bloque listo (quieto, palabras, edad);
- el lote limitado por cantidad;
- dos errores seguidos cortan;
- el offset avanza solo con lo guardado;
- el lock impide dos corridas.

**Aceptación.** Una corrida sin contenido nuevo no lanza `llama-server` y termina en menos de 1 s con cientos de historiales. Con bloques, el modelo se carga una sola vez por lote y, al terminar, no queda ningún proceso de `llama-server` vivo.
