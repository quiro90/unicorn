# 05 · Leer chats de DAEX

**Resultado.** Los chats de DAEX aportan al proyecto correspondiente. Un chat que también figura en el historial nativo de su proveedor no se procesa dos veces. Requiere identidad por mensaje y vínculo entre sesiones.

## Riesgo principal

DAEX ejecuta Claude Code, Codex y otros clientes que guardan su propio historial, y registra el ID de sesión del proveedor. Si ese historial está en una raíz que Unicorn ya lee, el mismo chat aparece en ambos lados. No ocurre solo con sesiones importadas: puede pasar con cualquier chat normal. Los directorios de cuenta de DAEX bajo `<ADE_HOME>/provider-homes/` quedan fuera de las raíces actuales y allí la transcripción de DAEX es la única fuente.

## Tareas

- [ ] Partir de proyectos identificados por registros locales del cliente o raíces conocidas, sin recorrer el disco. Leer `<proyecto>/.ade/transcripts/chat/<sessionId>.jsonl`. Tratar los worktrees con la resolución de proyecto de Unicorn. [Transcripciones](https://github.com/arul28/DAEX/blob/main/docs/features/chat/transcript-and-turns.md#persisted-transcript), [estructura local](https://github.com/arul28/DAEX/blob/main/docs/ARCHITECTURE.md) e [importaciones](https://github.com/arul28/DAEX/blob/main/docs/features/terminals-and-sessions/external-session-import.md).
- [ ] Reconstruir cada mensaje desde los eventos antes de entregarlo, porque el texto se guarda en fragmentos. Distinguir chats de terminales, avisos y mensajes delegados a subagentes.
- [ ] Localizar dónde guarda DAEX el ID de sesión del proveedor y entregarlo como vínculo. El core aplica la regla común: coinciden sesión vinculada, rol, huella y número de aparición. Una huella distinta se conserva, aunque el vínculo exista.
- [ ] Comprobar si el texto reconstruido coincide con el del proveedor tras la limpieza común. Si difiere de forma sistemática, por ejemplo en espacios o adjuntos, detener el paso y presentar opciones. No introducir similitud ni una excepción para DAEX.
- [ ] No añadir los directorios de cuenta de DAEX como raíces nuevas en este paso.
- [ ] Documentar cobertura, vínculo y solapamiento en `.litespec/docs/memoria.md` e `index.md`.

## Verificación requerida

- [ ] Aplicar la matriz del índice.
- [ ] Chat normal de DAEX sobre Codex, presente en ambos historiales y en los dos órdenes de llegada: una extracción y dos procedencias.
- [ ] Sesión de Codex importada y continuada de forma distinta en cada lado: el tramo común una vez y ambas continuaciones.
- [ ] Chat sin ID de proveedor o con historial nativo ausente: se conserva completo desde DAEX.

**Continuación.** Sin ejecutar. Empezar por localizar el ID del proveedor y comparar textos con un ejemplo sintético.
