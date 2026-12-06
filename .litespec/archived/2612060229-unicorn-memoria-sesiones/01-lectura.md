# 01 · Lectura de historiales en texto

**Recorrido actual.** `memory/history.rs` descubre los historiales de Claude Code (`~/.claude*/projects/*/*.jsonl`, todos los perfiles) y Codex (`~/.codex/sessions/`) para la memoria de archivos. El prototipo del paso 00 agregó `memory/sessions/transcript.rs`, que lee el texto, y `redact.rs`.

**Qué cambia.** La memoria de sesiones usa el mismo descubrimiento y lleva sus propios offsets en `sessions.db`: leer para una memoria no avanza a la otra.

## Tareas

- [x] `transcript::read(source, offset)`: por mensaje, rol (`user`, `assistant`, `summary`), texto, fecha, `cwd` y offset de inicio. Del lado de la IA, solo el texto final: sin razonamiento ni llamadas a herramientas. Las respuestas seguidas de la IA se unen en una.
- [x] Se descartan resultados de herramientas, mensajes de sistema o inyectados (`<system-reminder>`, guía del hook), sidechains y las líneas de Unicorn (`-- often used with:`, `-- related:`, `hint (...)`).
- [x] Resumen de compactación (Claude Code): entra como un mensaje más con rol `summary`.
- [x] Censura de secretos antes de cualquier modelo (`redact`): prefijos de claves conocidas, `Bearer …`, claves privadas y asignaciones `*_KEY=`, `*_TOKEN=`, `password=`, reemplazados por `[secret]`.
- [x] «Ya leído»: el historial solo crece al final. `offset` es hasta dónde se procesó. Si cambia `head_hash` o el archivo se achica, se relee desde 0 y se saltean los mensajes cuyo hash ya se procesó.
- [x] Proyecto: cada sesión va a la raíz de `stats::project_root` de su primer `cwd`. Los proyectos excluidos se saltean.

Sin turnos de «contexto»: con la memoria en Markdown, el modelo no cita, así que un bloque se lee solo.

## Pruebas

Historiales sintéticos de Claude Code y Codex en una carpeta temporal:
- el texto del usuario y el final de la IA están presentes;
- las herramientas, el razonamiento y las sugerencias de Unicorn no;
- los secretos salen censurados;
- el offset avanza;
- un archivo reescrito no reprocesa mensajes;
- un proyecto excluido se saltea.

**Aceptación.** Un historial sin cambios cuesta solo comparar tamaño y fecha (ms). Ningún resultado de herramienta ni secreto conocido llega al texto.
