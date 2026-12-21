# 02 · Eventos en caliente e integración

**Recorrido actual.** `run/mod.rs` arma la salida y `stats::record` anota la consulta después de responder. El hook (`unicorn-cli/src/hook.rs`) recibe en Claude Code `PreToolUse` con el matcher `Bash|PowerShell|Grep|Glob|WebSearch|WebFetch` (`installer/hooks.go`); `Read` no pasa por el hook. El daemon (`engine.rs::serve`) se cierra tras `idle` sin pedidos.

- [x] Eventos en `events.jsonl`, una línea JSON por evento: hora, raíz del proyecto, tipo (`search`, `open`, `edit`), huella de palabras de la búsqueda (si hay) y rutas relativas. Una sola escritura en modo append; si el archivo supera 8 MB, no se agrega nada. Nunca falla hacia afuera.
- [x] Desde Unicorn: una búsqueda anota los archivos que mostró (`search`); una lectura de archivo (`cat`, `head`, `sed -n`, `Get-Content`…) anota `open`.
- [x] Desde el hook de Claude Code: sumar `Read|Edit|Write|MultiEdit` al matcher de `PreToolUse` **solo para anotar** (`open` o `edit`), sin salida. Medir el costo del proceso del hook; si pasa de 15 ms en p95 en Windows, se deja solo `Edit|Write|MultiEdit`. Codex y los demás aprenden por las lecturas que pasan por Unicorn y por la exploración.
- [x] Integración (`memory::integrate`): lee el registro, agrupa por proyecto y por cercanía (eventos del mismo proyecto a menos de 10 minutos), suma uso conjunto entre archivos abiertos o editados juntos, y búsqueda → archivo cuando un `open`/`edit` sigue a un `search` que lo mostró o a uno de huella parecida. Una relación sugerida (paso 03) y no seguida suma `ignored`. Después vacía el registro (renombrar y borrar, para no perder lo que se agregue mientras tanto).
- [x] La llaman `engine::serve` antes de cerrarse por inactividad (si no hay exploración en curso) y `memory explore` al empezar.
- [x] Pruebas: el registro tolera líneas cortadas o inválidas; se respeta el tope de 8 MB; búsqueda seguida de apertura suma búsqueda → archivo; dos archivos editados en el mismo período suman uso; sugerencia no seguida suma `ignored`; el hook de `Read` no imprime nada y sale con 0.

**Aceptación.** Una búsqueda en caliente solo agrega una línea al registro, sin abrir la base. Integrar dos veces el mismo registro no duplica pesos.

**Verificación (2026-12-04).** `events.rs` (búsqueda → apertura, período de 10 minutos, sugerencia ignorada, registro con líneas inválidas integrado una vez, tope de 8 MB), `hook.rs` (`file_tool`), `cli.rs` (`searches_leave_memory_events_without_their_text_and_forget_all_empties_them`). La integración borra el registro recién después de guardar. **Medido en release:** el hook cuesta ~85 ms por llamada en Windows (un `Bash` de referencia, ~99 ms): pasa de 15 ms, así que `Read` salió del matcher y quedan `Edit|Write|MultiEdit|NotebookEdit`.
