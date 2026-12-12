# 04 · Leer el almacén adicional de Cursor

**Resultado.** Se recuperan conversaciones de Cursor que no están en `agent-transcripts`, sin repetir las que están en ambos almacenes. Requiere de 02 el origen «sesión dentro de una base».

## Tareas

- [x] Mantener el lector de `agent-transcripts`. Incorporar `~/.cursor/chats/<workspace>/<id>/store.db` en solo lectura. Verificar esquema y codificación antes de extraer. [Referencia externa de lectura](https://github.com/arul28/DAEX/blob/main/docs/features/terminals-and-sessions/external-session-import.md).
- [x] Resolver el proyecto con `meta.json` y los metadatos disponibles. No deducir una ruta de un hash. Sin proyecto comprobado, omitir.
- [x] Comprobar si ambos almacenes comparten ID de conversación. DAEX usa `store.db` como alternativa cuando falta la transcripción, lo que sugiere que contienen el mismo hilo. Con ID común, entregarlo como vínculo de sesión. Sin él, conservar ambos aportes y documentar el límite.
- [x] No elegir un archivo entero por tamaño o antigüedad, porque cada uno puede tener novedades.
- [x] Documentar cobertura, atribución y solapamiento en `.litespec/docs/memoria.md` e `index.md`.

## Verificación requerida

- [x] Aplicar la matriz del índice. Dos copias parciales del mismo hilo con vínculo: se extrae una vez lo común y se conservan las novedades de ambas, en cualquier orden de llegada.
- [x] Solo base, solo transcripción y base ilegible. Un fallo del lector nuevo no bloquea el existente.
- [x] Igual texto en conversaciones distintas: se conservan ambas.

**Evidencia** (12 de diciembre de 2026, Windows, datos sintéticos). El formato sale del lector público de DAEX, que lo contrastó con 42 bases reales; no hay documentación de Cursor. Los dos almacenes comparten el ID de conversación. La huella de un mensaje no sirve de ID, porque dos iguales comparten una. La limpieza de `<user_query>` se aplica a los dos. Pruebas `readers::cursor` y `both_cursor_stores…`. Pasan.

**Docs:** `memoria.md`: segundo almacén, vínculo por ID y límite si cada almacén corta distinto.
