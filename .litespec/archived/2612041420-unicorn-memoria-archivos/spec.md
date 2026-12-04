# Unicorn · Memoria de archivos (relaciones por uso)

Estado del cambio: **archived** (2026-12-04, **v0.4.3**; archivo autorizado por el usuario: «ya archivemos este spec»). Diseño acordado en la charla del 2026-12-04; implementación autorizada («Sí, seguí»). Commit y push pendientes de pedido. Lo no medido (ranking, Blink, prueba a mano del Manager) pasa al bench serio. Es independiente de la [memoria de sesiones](../../specs/2612041421-unicorn-memoria-sesiones/spec.md) (borrador, con LLM, base aparte).

## Resultado y límites

El agente deja de buscar 30 veces los mismos archivos. Unicorn recuerda qué archivos **se usan juntos** y qué archivo **terminó usando** una búsqueda parecida, y cuando la salida de una búsqueda tiene que ver, agrega **una línea**:

```
-- often used with: auth/refresh.rs, ws/client.ts
```

- **Sin fe ciega.** La relación solo propone candidatos. Antes de mostrar uno se comprueba que tenga que ver con la búsqueda actual; si no tiene, no sale nada.
- **Sin texto de conversaciones.** Se guardan rutas relativas al proyecto, pesos, contadores y huellas de palabras (hashes, como `stats.json`). Nada de prompts, respuestas ni código.
- **Sin LLM.** Git, rutas de los historiales de los agentes, el léxico del motor y Blink solo si el daemon ya está cargado.
- **Lo pesado va aparte.** La exploración (historiales y Git) es un proceso que se lanza **solo desde el Manager**. En caliente, Unicorn solo lee una consulta indexada y agrega un evento a un registro; nunca espera por la memoria ni falla por ella.
- **Siempre activa.** No hay interruptor: la memoria de archivos no se apaga, se vacía (botón **Vaciar memoria** del Manager). La de sesiones sí será opcional.
- **Sin retrocompatibilidad.** Formatos nuevos; el usuario borra el estado actual de Unicorn.
- Toda salida al agente en inglés. Los comentarios del código explican el por qué, en español.

## Almacenamiento

Carpeta nueva `~/.unicorn/memory/` (con `UNICORN_HOME` en los tests). La de sesiones irá en la misma carpeta, en otra base.

| Archivo | Qué es | Quién escribe |
|---|---|---|
| `relations.db` | SQLite (WAL, `auto_vacuum = INCREMENTAL`), global con clave por proyecto | Exploración e integración de eventos (un escritor a la vez) |
| `events.jsonl` | Registro de eventos, una línea por evento, solo agregar | Unicorn en caliente y el hook |
| `explore.json` | Progreso de la exploración (fase, proyecto, %, PID, inicio, error) | Exploración |
| `explore.lock` | PID de la exploración en curso | Exploración |

Tablas de `relations.db` (nombres orientativos; el paso 00 los fija):

- `projects(id, root, excluded, explored_at)`: `root` con la regla de `stats::project_root`.
- `files(id, project, path)`: ruta relativa a la raíz, con `/`.
- `pairs(a, b, git, used, shown, ignored, last_use)`: par no ordenado (`a < b`). `git` es el peso de los commits; `used`, las veces que se usaron juntos; `shown` e `ignored`, las veces que se mostró la relación y las que el agente no la siguió.
- `queries(fingerprint, file, used)`: búsqueda (huella de `stats::fingerprint`) → archivo que se terminó leyendo o editando.
- `sources(path, offset, head_hash, size)`: hasta dónde se leyó cada historial; `head_hash` de los primeros 4 KB detecta un archivo reemplazado.
- `repos(project, last_commit)`.

**Presupuesto.** `[memory] relations_mb`, entre **300 y 1024** (300 por defecto; fuera de rango es un error de configuración). El uso real esperado es de pocos MB por proyecto: el tope es una garantía, no una meta. Cuando la base pasa el 90 % del tope, se borran los pares de menor puntaje hasta el 75 % y se hace `incremental_vacuum`. Cada exploración revisa los archivos guardados: el que ya no existe se borra con todas sus relaciones (y en caliente, uno que no existe nunca se sugiere).

**Olvido por uso, no por fecha.** El puntaje de un par es `git + 2·used − ignored`. Con cada integración, los pares de un proyecto **con actividad** que no se usaron se debilitan un poco (factor fijo, ver paso 00). Un proyecto sin actividad no pierde nada: volver a un repo después de meses encuentra sus relaciones intactas.

## Concurrencia

Nada bloquea a nadie: el agente, el Manager y la exploración son procesos distintos.

- **WAL:** quien lee no espera a quien escribe, y al revés.
- **Escrituras en lotes cortos:** la exploración guarda cada ~500 commits o cada historial, no un proyecto entero en una transacción. Si se cancela, lo guardado queda completo.
- **En caliente nunca se espera:** lectura con `busy_timeout` de 20 ms. Si la base no está, está ocupada o falla, la línea no sale y el resto de la salida es la de siempre.
- **En caliente no se escribe la base:** solo se agrega una línea a `events.jsonl` (una sola escritura de menos de 1 KB en modo append). Si el registro supera 8 MB, se deja de agregar hasta que se integre.
- **Integración de eventos:** la hace el daemon `unicorn engine` antes de cerrarse por inactividad, y la exploración al empezar. Si hay una exploración en curso (`explore.lock` con PID vivo), el daemon la pospone.
- **Una exploración a la vez:** un lock con PID; un PID muerto se descarta. El Manager muestra la que está en curso en vez de lanzar otra.
- **Prioridad baja:** `BELOW_NORMAL_PRIORITY_CLASS` en Windows y `nice` en Linux y macOS, con un solo hilo.

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| 00 | [Base de relaciones, presupuesto y olvido](00-base.md) | — | done |
| 01 | [Exploración de historiales y Git](01-exploracion.md) | 00 | done |
| 02 | [Eventos en caliente e integración](02-eventos.md) | 00 | done |
| 03 | [Línea `often used with` verificada](03-sugerencia.md) | 00, 02 | done |
| 04 | [Pestaña Memorias en el Manager](04-manager.md) | 01 | done |
| 05 | [Medición mínima y documentación](05-verificacion.md) | 01, 02, 03, 04 | partial |

Aceptación global: con una exploración hecha sobre historiales reales, la línea aparece pocas veces y, cuando aparece, suele nombrar el archivo que el agente terminó abriendo (medición del paso 05). Sin base (antes de explorar o después de vaciar), la salida es idéntica byte a byte a la actual. La lectura en caliente no supera 5 ms en p95, ni en el peor caso los 20 ms del `busy_timeout`.

## Fuera de este cambio

- La memoria de sesiones (temas, objetivos, decisiones): [borrador aparte](../../specs/2612041421-unicorn-memoria-sesiones/spec.md).
- Las relaciones como señal de **ranking**. En v0.4.1 el grafo de llamadas como señal se midió y se borró (ver [cli.md](../../docs/cli.md)); acá solo se mide como variante en el paso 05 y se adopta si gana.
- Lectores de Cursor, Antigravity, Gemini CLI y opencode: después de confirmar sus formatos. Este cambio lee **Claude Code y Codex**.

## Estado de la implementación (2026-12-04)

- **Hecho:** `unicorn-core/src/memory/` (`store`, `events`, `history`, `git`, `explore`, `suggest`, `eval`), `[memory] relations_mb`, comandos ocultos `unicorn memory explore|status|list|forget|exclude` y `admin memory-eval`, eventos desde el CLI y el hook de Claude Code (`Edit|Write|MultiEdit|NotebookEdit`; `Read` se sacó por costo), integración al cerrar el daemon, pestaña Memorias del Manager con Controlar. Rust, Go y frontend en verde.
- **Medido** ([bench-dev/memoria.md](../../docs/bench-dev/memoria.md)): exploración real de 280 historiales en 87 s (debug), base de 1,3 MB; con corte a 7 días la línea sale en el 13,9 % de los turnos y acierta el 63,2 %.
- **Cambios sobre el diseño:** la lectura en caliente abre la base solo lectura (abrir en escritura recreaba el WAL en cada consulta); se comprueban como mucho 6 candidatos, primero por ruta y después sus primeros 4 KB. Los lectores van juntos en `memory/history.rs`. Se borran los proyectos que quedan sin archivos.
- **Release (2026-12-04):** la sugerencia tarda p50 3,6 ms y p95 5,9 ms (24 consultas; la primera en frío, 21 ms), apenas sobre el objetivo de 5 ms. El hook cuesta ~85 ms por llamada en Windows (casi todo lanzar el proceso): por la regla del paso 02, `Read` salió del matcher.
- **Pendiente:** verificación con Blink cuando el daemon está cargado, variante de ranking y prueba a mano del Manager.
