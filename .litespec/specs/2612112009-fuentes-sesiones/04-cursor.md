# 04 · Leer el almacén adicional de Cursor

**Resultado.** Se recuperan conversaciones de Cursor que no están en `agent-transcripts`, sin repetir las que están en ambos almacenes. Requiere de 02 el origen «sesión dentro de una base».

## Tareas

- [ ] Mantener el lector de `agent-transcripts`. Incorporar `~/.cursor/chats/<workspace>/<id>/store.db` en solo lectura. Verificar esquema y codificación antes de extraer. [Referencia externa de lectura](https://github.com/arul28/DAEX/blob/main/docs/features/terminals-and-sessions/external-session-import.md).
- [ ] Resolver el proyecto con `meta.json` y los metadatos disponibles. No deducir una ruta de un hash. Sin proyecto comprobado, omitir.
- [ ] Comprobar si ambos almacenes comparten ID de conversación. DAEX usa `store.db` como alternativa cuando falta la transcripción, lo que sugiere que contienen el mismo hilo. Con ID común, entregarlo como vínculo de sesión. Sin él, conservar ambos aportes y documentar el límite.
- [ ] No elegir un archivo entero por tamaño o antigüedad, porque cada uno puede tener novedades.
- [ ] Documentar cobertura, atribución y solapamiento en `.litespec/docs/memoria.md` e `index.md`.

## Verificación requerida

- [ ] Aplicar la matriz del índice. Dos copias parciales del mismo hilo con vínculo: se extrae una vez lo común y se conservan las novedades de ambas, en cualquier orden de llegada.
- [ ] Solo base, solo transcripción y base ilegible. Un fallo del lector nuevo no bloquea el existente.
- [ ] Igual texto en conversaciones distintas: se conservan ambas.

**Continuación.** Sin ejecutar. Si el esquema no puede verificarse con documentación o un ejemplo sintético fiable, marcar el paso `blocked` y pedir una muestra.
