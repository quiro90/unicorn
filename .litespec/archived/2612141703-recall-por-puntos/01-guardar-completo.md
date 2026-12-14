# 01 Guardar completo

Estado: done · Requiere: —

## Resultado

Cada punto que escribe el modelo, o que corrige la persona, se guarda entero.

## Cambios

- `topics.rs`:
  - Eliminar `MAX_LINE` y `MAX_LINES`, y su uso en `clamp`. Quedan `MAX_TITLE` y `MAX_TAGS`.
  - En `save`, quitar el `truncate` de `line_vectors`: existía por el recorte de líneas.
- `edit.rs`: el texto de una línea solo pierde los espacios de los bordes. El título conserva su tope.
- `extract::parse`: quitar solo los marcadores de lista, cita o título del comienzo (`-`, `*`, `>`, `#` seguidos de espacio), sin tocar la negrita. Sigue descartando bloques de código y ecos de la plantilla.

## Tests

- Una línea de más de 400 caracteres y una nota de más de 30 líneas se guardan completas, con un vector por línea.
- Una corrección larga desde `edit_note` queda completa; un título largo se sigue cortando a 200.
- `- **Decidido:** usar X` conserva la negrita; `- idea`, `* idea`, `> idea` y `## idea` pierden solo el marcador.
- Adaptar `notes_are_clamped` y `cleanup_keeps_a_topic_with_a_decision`, que usan las constantes eliminadas.

## Aceptación

- No queda ningún corte por largo o cantidad de líneas entre `parse` y la tabla `lines`.
