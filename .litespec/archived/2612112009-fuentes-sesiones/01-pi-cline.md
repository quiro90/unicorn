# 01 · Leer sesiones de Pi y Cline

**Resultado.** Los historiales locales de Pi y Cline aportan conversaciones al proyecto de sus metadatos. Validan el contrato común con dos formas nuevas: un árbol de mensajes y un JSON que se reescribe entero. Requiere identidad por mensaje, marca de relectura y fecha conocida del bloque.

## Tareas

- [x] Incorporar ambos en `history::discover` y junto a los lectores de `sessions/agents.rs`. Mantener `discover_for_files` intacto.
- [x] Pi. Resolver `PI_CODING_AGENT_DIR` o `~/.pi/agent`, con sesiones en `sessions/<directorio>/<fecha>_<id>.jsonl`. Tomar `id` y `cwd` de la cabecera. [Formato de Pi](https://docs.pi.dev/latest/session-format).
- [x] Pi, identidad. Los ID de entrada suelen tener 8 caracteres y solo valen dentro de su sesión. `/fork` y `/clone` crean otro archivo con `parentSession`. Comprobar si las entradas copiadas conservan ID y fecha. Si los conservan, usar la sesión de origen como sesión original; si no, usar el vínculo registrado.
- [x] Pi, árbol. Seguir `id` y `parentId` para no unir ramas alternativas como una secuencia. Cada rama aporta solo sus mensajes propios, porque una alternativa abandonada también es historia. Excluir `compaction`, `branch_summary` y entradas de extensiones. La función que reconstruye ramas no depende de Pi, porque OpenClaw usa la misma estructura en 02.
- [x] Pi, avance. Al leer desde un offset puede faltar el padre de una entrada. Leer el árbol completo cuando el archivo cambió y dejar que la identidad filtre lo conocido.
- [x] Cline. Resolver `CLINE_SESSION_DATA_DIR` o `~/.cline/data/sessions/<id>/`. Vincular `<id>.json`, que trae el `cwd`, con `<id>.messages.json`. Usar el `id` estable de cada mensaje. Omitir archivos con `agent` distinto de `lead`. [Contrato de mensajes](https://github.com/cline/cline/blob/main/sdk/packages/core/docs/messages-contract-v1.md) y [metadatos](https://github.com/cline/skills/blob/main/skills/cline-session-search/SKILL.md).
- [x] Cline, avance. El archivo se reescribe entero y `updated_at` cambia al comienzo, por lo que cada cambio es una relectura completa. Guardar como avance la cantidad de mensajes leídos, no bytes. Un JSON incompleto no aporta nada y se reintenta.
- [x] Cline, fechas. Su contrato solo garantiza `ts` en los mensajes del asistente. La fecha de la nota sale de la primera conocida del bloque.
- [x] Actualizar tabla, rutas, variables y estado de verificación en `.litespec/docs/memoria.md` y la cobertura de `.litespec/docs/index.md`.

## Verificación requerida

- [x] Aplicar la matriz del índice a ambos.
- [x] Pi: dos ramas desde el mismo padre. El tramo común se extrae una vez, cada rama aporta lo suyo y ninguna aparece como continuación de la otra. Añadir una rama después de la primera pasada. Bifurcar a otro archivo y comprobar una sola extracción del tramo copiado.
- [x] Cline: interrumpir la escritura del JSON, completarla y sumar un turno. Solo ese turno llega a Gemma, también si la sesión pasa varias corridas en espera. Una pregunta sin `ts` con respuesta fechada es recuperable con `--since`.
- [x] Dos perfiles con el mismo nombre de archivo, manifiesto ausente y dos mensajes de igual texto con ID distinto. Se conservan ambos mensajes.

**Evidencia** (12 de diciembre de 2026, Windows, datos sintéticos). `/fork` y `/clone` copian las entradas con ID y fecha, según el [código de Pi](https://github.com/earendil-works/pi/blob/main/packages/coding-agent/src/core/session-manager.ts): se entrega el vínculo con la sesión de origen, cuyo ID está en el nombre del archivo. Pruebas `readers::{tree,pi}` y `run::tests::sources` (`each_client…`, `pi_branches…`, `a_pi_fork…`, `a_cline_file…`, `notes_of_the_new_clients…`). Pasan.

**Docs:** `memoria.md`: relectura completa y número de orden como avance; ramas en bloques aparte; sesión e ID de Pi y Cline.
