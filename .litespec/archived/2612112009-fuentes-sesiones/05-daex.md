# 05 · Leer chats de DAEX

**Resultado.** Los chats de DAEX aportan al proyecto correspondiente. Un chat que también figura en el historial nativo de su proveedor no se procesa dos veces. Requiere identidad por mensaje y vínculo entre sesiones.

## Riesgo principal

DAEX ejecuta Claude Code, Codex y otros clientes que guardan su propio historial, y registra el ID de sesión del proveedor. Si ese historial está en una raíz que Unicorn ya lee, el mismo chat aparece en ambos lados. No ocurre solo con sesiones importadas: puede pasar con cualquier chat normal. Los directorios de cuenta de DAEX bajo `<ADE_HOME>/provider-homes/` quedan fuera de las raíces actuales y allí la transcripción de DAEX es la única fuente.

## Tareas

- [x] Partir de proyectos identificados por registros locales del cliente o raíces conocidas, sin recorrer el disco. Leer `<proyecto>/.ade/transcripts/chat/<sessionId>.jsonl`. Tratar los worktrees con la resolución de proyecto de Unicorn. [Transcripciones](https://github.com/arul28/DAEX/blob/main/docs/features/chat/transcript-and-turns.md#persisted-transcript), [estructura local](https://github.com/arul28/DAEX/blob/main/docs/ARCHITECTURE.md) e [importaciones](https://github.com/arul28/DAEX/blob/main/docs/features/terminals-and-sessions/external-session-import.md).
- [x] Reconstruir cada mensaje desde los eventos antes de entregarlo, porque el texto se guarda en fragmentos. Distinguir chats de terminales, avisos y mensajes delegados a subagentes.
- [x] Localizar dónde guarda DAEX el ID de sesión del proveedor y entregarlo como vínculo. El core aplica la regla común: coinciden sesión vinculada, rol, huella y número de aparición. Una huella distinta se conserva, aunque el vínculo exista.
- [x] Comprobar si el texto reconstruido coincide con el del proveedor tras la limpieza común. Si difiere de forma sistemática, por ejemplo en espacios o adjuntos, detener el paso y presentar opciones. No introducir similitud ni una excepción para DAEX.
- [x] No añadir los directorios de cuenta de DAEX como raíces nuevas en este paso.
- [x] Documentar cobertura, vínculo y solapamiento en `.litespec/docs/memoria.md` e `index.md`.

## Verificación requerida

- [x] Aplicar la matriz del índice.
- [x] Chat normal de DAEX sobre Codex, presente en ambos historiales y en los dos órdenes de llegada: una extracción y dos procedencias.
- [x] Sesión de Codex importada y continuada de forma distinta en cada lado: el tramo común una vez y ambas continuaciones.
- [x] Chat sin ID de proveedor o con historial nativo ausente: se conserva completo desde DAEX.

**Decisión del usuario** (12 de diciembre de 2026). El texto del proveedor difiere de forma sistemática: DAEX antepone `[DAEX launch directive] … User request:` en el primer mensaje y al cambiar de modo. Se quita en la limpieza común y se compara antes del modelo; si aun así no coincide, se procesa igual. La identidad no cambia.

**Evidencia** (12 de diciembre de 2026, Windows, datos sintéticos según el código de DAEX). El ID del proveedor está en `cache/chat-sessions/<id>.json`. Pruebas `readers::daex`, `a_daex_chat_over_codex…` en los dos órdenes y `a_daex_chat_in_a_worktree…`. Pasan. Sin probar por separado: sesión importada que DAEX bifurca.

**Corrección** (12 de diciembre de 2026). Con `ade.db` ocupada o los metadatos a medio escribir, el chat iba al proyecto principal o perdía sus vínculos. Ahora espera a la próxima corrida. Prueba `a_daex_chat_waits_until…`. Pasa.

**Docs:** `memoria.md`: proyectos de `projects.json`, vínculos por cliente y limpieza del preámbulo.
