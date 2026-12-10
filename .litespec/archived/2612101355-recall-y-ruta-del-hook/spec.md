# Recall por prioridad de proyecto y hook sin depender del PATH

Estado del cambio: **done**: archivado el 2026-12-10 a pedido del usuario («archiva el spec»).

## Pedido y acuerdo (2026-12-10)

Origen: dos fallas que notó el usuario.
- El aviso «A hook gave no usable answer» en Claude Code. Los transcripts muestran `unicorn: command not found` (código 127) en todas las sesiones de Alexia abiertas antes de que `~/.unicorn/bin` estuviera en el PATH. Cada sesión fija su PATH al arrancar. Como la ruta tiene espacios (`C:\Users\Juan Quiroga\…`), el hook queda instalado como `unicorn` a secas y depende de ese PATH. `dev.jsonl` no registra nada porque el binario nunca arranca.
- `recall "alexia"` desde el repo de unicorn responde `no session memory for this`: busca solo en el proyecto actual y la salida no dice que existen otros.

Acuerdo, con las palabras del usuario: «busqueda normal busca proyecto actual por prioridad + otros proyectos cuando los topicos sean de otro proyecto lo especificaria … sacaria directamente el "all"»; SKILL «concreto breve pero detallado … sacamos el --all»; el benchmark **no** se excluye («no quiero harcodear exclusiones»). Pidió además «Clean Code, responsabilidades separadas, no dupliques codigo».

Autorización: implementar 01–02 («hagamos del 1 al 4»). Sin commit, archivo ni push.

## Continuidad

- `replace`: el alcance de `recall`. Se borra `--all` y el filtro por proyecto: siempre busca en todos, primero el proyecto actual. Se mantiene `--project R`, que pasa a indicar qué proyecto tiene prioridad. Compatibilidad `breaking-approved` para el flag `--all`.
- `extend`: la invocación de `unicorn` desde el hook de Claude Code y desde el comando reescrito. Los demás clientes quedan igual.

## Aceptación general

- Desde `Desarrollo\unicorn`, `unicorn recall "boleta"` muestra los temas de Alexia marcados con `project: C:\Educaria\Alexia CL\Desarrollo`. Los temas del proyecto actual que coinciden salen siempre antes.
- `-- N more topics` siempre lista títulos.
- `settings.json` de Claude queda con `"C:/Users/Juan Quiroga/.unicorn/bin/unicorn.exe" hook …`. Si `unicorn` no está en el PATH, el comando reescrito usa la ruta entre comillas según la shell.
- Verificación: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y, en `installer/`, `gofmt -l .`, `go vet ./...` y `go test ./...`.

## Pasos

| Paso | Requiere | Estado |
|---|---|---|
| [01 Recall por prioridad de proyecto](01-recall-prioridad.md) | — | done |
| [02 Hook con la ruta del binario](02-hook-ruta.md) | — | done |

## Verificación del cambio (2026-12-10)

- `cargo fmt --all --check` ok. `cargo clippy --workspace --all-targets -- -D warnings` ok.
- `cargo test --workspace`: todo verde, después de ajustar la SKILL a 449 tokens. La primera corrida falló `every_command_in_the_skill_is_whitelisted` con 471 tokens. Se recortó el relleno de alineación del bloque web y la línea quedó en `"title/1-3 words" … (UTC; code wins; this project first)`.
- `installer`: `gofmt -l .` vacío, `go vet ./...` y `go test ./...` ok.
- Sin verificar, a cargo del usuario (anotado en Pendientes de `docs/index.md`): reinstalar desde el Manager y ver `"C:/Users/Juan Quiroga/.unicorn/bin/unicorn.exe" hook …` en `~/.claude/settings.json`. `installer/payload/SKILL.md` se regenera con el build.

## Cierre

- Docs: `memoria.md` (En caliente), `cli.md` y `hook.md`, actualizados en el mismo cambio. `README.md`: la fila de memoria de sesiones sin `--all`. `index.md`: en Pendientes, la prueba a mano del hook de Claude.
