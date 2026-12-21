# 01 · `llama-server` no sobrevive a su corrida

## Resultado

- Si `unicorn memory sessions` termina de cualquier forma (fin normal, error, el Programador de tareas o el Manager lo matan), `llama-server` termina con él. Hoy solo lo cierra `Drop for Server`, que no corre si el proceso muere.
- La tarea de Windows no corta la corrida: su límite pasa a ser mayor que la corrida más larga posible (`max_minutes` + `AWAY_BUDGET` del paso 03 + margen).

## Código

- `crates/unicorn-core/src/memory/sessions/server.rs`:
  - **Windows:** `Server::start` crea un *job object* con `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` y asigna el hijo. El `HANDLE` vive en `Server` (campo `job`); al morir la corrida, el sistema cierra el handle y mata el hijo. `windows-sys`: sumar `Win32_System_JobObjects` y `Win32_Security` si hace falta.
  - **Linux:** `pre_exec` con `prctl(PR_SET_PDEATHSIG, SIGKILL)`. Se mantiene a través del `exec` de `nice` y de `llama-server` (solo se borra en binarios set-uid). `libc` pasa a ser dependencia también en Linux (`cfg(unix)`).
  - **macOS:** sin equivalente simple; queda como límite documentado (el Manager ya termina corrida y `llama-server` al Cancelar o Desinstalar).
  - Una sola función por plataforma, `bind_to_parent(&mut Command)` o `bind_to_job(&Child)`, llamada desde `start`; sin traits.
- `installer/schedule.go` `windowsTask`: `ExecutionTimeLimit` = `PT3H`. Comentario del porqué y de qué constantes de Rust dependen (`run::AWAY_BUDGET`, `Sessions::max_minutes` máximo).

## Tareas

- [ ] Job object en Windows y `PR_SET_PDEATHSIG` en Linux, con comentario del porqué.
- [ ] Test (Windows y Linux, `#[cfg]`): un proceso auxiliar lanza `Server::start` contra un binario falso que duerme (por ejemplo, el propio test binario con un argumento) y se mata con `kill`; el hijo desaparece en ≤ 2 s. Si el test no es estable en CI, queda como verificación manual y se anota.
- [ ] `schedule_test.go`: el XML declara `PT3H`.

## Aceptación

- Matar `unicorn.exe` durante una corrida real deja sin `llama-server` en el Administrador de tareas (manual, Windows).
- `go test ./...` y `cargo test -p unicorn-core sessions::server` pasan.

Docs: paso 07 (`memoria.md`, `instalador.md`).
