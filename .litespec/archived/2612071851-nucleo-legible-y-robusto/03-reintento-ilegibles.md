# 03 · El índice reintenta archivos ilegibles

**Resultado.** Un archivo que quedó guardado como `Unreadable` (bloqueado, sin permiso) vuelve a leerse en cada actualización del índice. Si ya se puede leer, queda indexado como texto aunque su tamaño y su fecha no hayan cambiado.

**Punto de partida.**
- `read_record` ([write.rs:198](../../../crates/unicorn-core/src/index/write.rs)) guarda `FileKind::Unreadable` si falla `content::bytes`.
- `detect_changes` ([write.rs:167](../../../crates/unicorn-core/src/index/write.rs)) da por inalterado todo archivo con el mismo tamaño y la misma fecha, también los `Unreadable`.
- La búsqueda lo lee igual desde disco ([corpus.rs:189](../../../crates/unicorn-core/src/corpus.rs)), así que el resultado es correcto pero cada consulta paga esa lectura y el índice nunca tiene su texto.

**Decisiones.**
- `detect_changes` considera cambiado un archivo cuya fila es `Unreadable`. `Known` ya trae `kind` (lo usa `read_record`).
- El caso de `same_content` en `update` no debe convertir esa fila en `touch_file`: con hash 0 guardado y bytes legibles, el hash difiere y va por `replace_file`. Confirmarlo en el test.

**Tareas**

- [x] Condición `Unreadable` en `detect_changes`, con un comentario del porqué (la lectura falló por algo transitorio).
- [x] Test de regresión.

**Comprobaciones (requeridas).** Test portable: indexar un archivo legible; cambiar a mano su fila a `kind = Unreadable`, `hash = 0` y sin texto, con el tamaño y la fecha reales; `update` → la fila queda `Text`, con texto, y el reporte la cuenta como actualizada.

**Hecho (2026-12-07).** Condición `kind != Unreadable` en `detect_changes`. Test `an_unreadable_file_is_read_again_on_the_next_update` (queda `Text`, cuenta como actualizado).
Docs: busqueda — un archivo ilegible se reintenta en cada actualización.
