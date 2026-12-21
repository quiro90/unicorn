# 04 · `post-tool` y sugerencias sobre la misma memoria

**Resultado:** el `post-tool` y la línea `-- often used with:` usan `memory::recent` con la ventana y la clave por agente. Se borra la memoria vieja.

Requiere de 02: `Recent::load`, `shown_at`, `remember`, `save`.

## Diseño

- **`run/after.rs` (`reduce_with`):**
  - Reemplazar `recent::Run`, `recent::Table`, `find` y `same_as` (mismo comando o patrones, misma carpeta y tamaño) por `Recent`. La repetición ya no se detecta por comando: dentro de la ventana, lo que este agente ya vio se saca de la salida (`drop_shown`, con rutas en vez de hashes) y se pagina lo que queda.
  - Si no queda nada, `as_is` (la salida tal cual hasta el techo), como hoy en la tercera vez. Desaparecen el conteo `times` y `AS_IS_FROM`.
  - `shown_keys` pasa a devolver rutas para `remember`.
  - Los textos `-- same command as …` cambian a `-- already shown … ago; showing the N … not shown then`.
- **`memory/suggest.rs`:** `REPEAT_SECS` y `memory-shown.json` (por proyecto) se reemplazan por `Recent`: una sugerencia no se repite al mismo agente dentro de la ventana, y lo sugerido se anota con `remember`. Lo sugerido se anota con `kind: suggested` (paso 02); las búsquedas del paso 03 solo miran `shown`.
- **Borrar:** `crates/unicorn-core/src/run/after/recent.rs`, la carpeta `run/after/` si queda vacía, `STATE_FILE`, `load_state` y lo que quede sin uso en `suggest.rs`.

## Tareas

- [x] `after.rs` sobre `Recent`; actualizar `tests::a_repeated_command_gets_what_was_not_shown` y los afines a la nueva regla (por ventana y agente).
- [x] `suggest.rs` sobre `Recent`; adaptar `tests::nothing_without_a_base_or_when_the_file_is_already_shown`.
- [x] Borrar el código viejo y comprobar con `cargo clippy` que no queda nada sin uso.

## Aceptación

- `post-tool`: una salida grande, otra salida distinta del mismo agente dentro de la ventana saca lo ya visto; otro agente recibe la página completa (test).
- Sugerencias: no se repiten al mismo agente en la ventana y sí a otro (test).
- `rg "REPEAT_SECS|AS_IS_FROM|memory-shown|recent::Table" crates` sin resultados.

## Evidencia

- `after.rs`: `reduce` carga `Recent` y `reduce_with` la recibe (los tests la inyectan con `Recent::load_in`). `drop_shown` saca lo que el agente ya vio; con algo nuevo, `-- already shown N s ago; showing the N … not shown then`; sin nada nuevo, `as_is` con `-- all already shown …`. `shown_paths` reemplaza a `shown_keys`. Se borró `run/after/recent.rs` (`git rm`).
- `suggest.rs`: sin estado propio; `Request::suggested_before` trae lo ya sugerido y `Paging::memory_line` lo toma de `Recent` y deja lo nuevo en `Paging::suggested`. Se evitó un segundo escritor de `recent.json` en la misma búsqueda.
- Tests: `what_the_agent_already_saw_leaves_the_next_output`, `when_the_agent_saw_everything_the_output_goes_as_is`, `what_the_agent_was_already_suggested_is_not_repeated` y los existentes adaptados. Verdes.
- `rg "REPEAT_SECS|AS_IS_FROM|memory-shown|recent::Table|same command|shown_keys" crates installer`: sin resultados.

Estado: done.

Docs: hook/memoria — el `post-tool` usa la memoria corta por ventana y agente, no por comando; la sugerencia no escribe estado.
