# dev-log: registro de diagnóstico que solo existe en compilaciones de prueba

Estado del cambio: **done** (2026-12-09).

## Objetivo

Ver qué pasa cuando algo falla o anda mal (arranque, lectura del evento del hook, decisión, respuesta, trabajo posterior, engine, red, memoria de sesiones) sin dejar nada de eso en el binario de release. Motivo: Claude Code a veces avisa que «un hook no dio una respuesta usable» y no hay forma de saber si fue un cuelgue, un panic, una salida vacía o lentitud.

Fuera de alcance: cambiar el comportamiento del hook o de la búsqueda; logs en el binario de release; el Manager (Go); `llama-server.log` (salida del servidor, sigue igual).

## Pedido y acuerdo (Explore confirmado, 2026-12-09)

- Feature nueva **`dev-log`**, con todos los logs útiles: si falla, si algo lo hace mal, si corre `pre-tool` o `post-tool`, y lo que haga falta para diagnosticar.
- **`dev-pace` queda solo para el cambio de comportamiento** (ausencia a 1 min). El registro del ritmo de sesiones pasa a `dev-log`.
- **Datos sensibles:** se registra todo lo útil (comandos completos, entrada del hook, rutas). Es una compilación de prueba explícita y nunca va en una release. Excepción explícita a la regla de `AGENTS.md` sobre logs; se documenta ahí.
- **Rotación:** tope de 5 MB. Al llenarse, `dev.jsonl` pasa al siguiente número libre `dev.old1.jsonl`, `dev.old2.jsonl`… y se empieza uno nuevo. **Nunca se borra nada automáticamente**; el borrado es manual.
- **Scripts de build:** flags `--dev-log`, `--dev-pace` y `--debug` (= `dev-log`; no incluye `dev-pace`), con la misma forma `--x`/`-x` que los existentes, en `unicorn_build.ps1` y `unicorn_build.sh`.
- **Calidad (pedido explícito):** arquitectura limpia (SOLID), responsabilidades bien divididas, sin duplicidades; el mejor código posible de entrada sin romper nada. Sin retrocompatibilidad ni legacy: el proyecto no tiene usuarios.

Autorizaciones: implementación de todos los pasos autorizada el 2026-12-09 («si implementalo»). Archivo: no autorizado.

## Decisiones compartidas

### Arquitectura (una responsabilidad por pieza, sin duplicar)

- **Un solo dueño del registro: `unicorn-core/src/devlog/` (nuevo).** Ningún otro módulo abre, rota ni da formato a archivos de log. Partes:
  - `mod.rs`: la API pública (macro `dev_log!`, `init`, `FEATURES`) y el contexto del proceso (pid, instante de inicio, etiqueta del proceso).
  - `sink.rs`: escribir una línea y rotar. Recibe la carpeta por parámetro, para probarlo con una carpeta temporal.
  - `panic.rs`: el panic hook que registra y después llama al hook anterior (el mensaje por stderr no cambia).
- **Quien instrumenta solo llama a `dev_log!`** en el borde de su responsabilidad (la entrada de la CLI, la decisión del hook, el cliente de red, la conexión al engine). No mide de nuevo lo que ya mide otro: el tiempo y el tamaño de un comando salen de `stats::Sample` (`stats/mod.rs`), no de un cronómetro nuevo.
- **Sin feature no queda nada.** `dev_log!` se define dos veces en `devlog/mod.rs` con `#[cfg]` en la definición (no en la expansión, que se evaluaría en el crate que llama). La versión apagada expande a una rama `if false` que solo referencia los argumentos: compila los tipos, no deja variables sin uso (clippy `-D warnings`) y el optimizador la elimina. En release no quedan ni el código ni los nombres de evento ni la ruta `dev.jsonl`.
- **El hook decide en un lugar y registra en otro.** La decisión del hook pasa a ser un resultado tipado con el motivo cuando no responde (hoy `respond_to` devuelve `Option` y el motivo se pierde). `hook::answer` es el único que registra esa decisión y escribe la respuesta.
- `unicorn-cli` tiene su feature `dev-log = ["unicorn-core/dev-log"]`, igual que hoy `dev-pace`.

### Formato y lugar

- Archivo: `<carpeta de usuario>/logs/dev.jsonl` con `index::user_dir()` (respeta `UNICORN_HOME`: las pruebas no tocan el real). Carpeta `logs/` nueva.
- Una línea JSON por evento, con estos campos comunes: `at_ms` (hora Unix en ms), `pid`, `ms` (desde el inicio del proceso), `proc` (etiqueta del proceso: `hook pre-tool`, `rg`, `engine`, `memory sessions`…), `area` (`process`, `hook`, `run`, `engine`, `neural`, `net`, `config`, `sessions`), `event` y los campos propios del evento.
- Rotación: antes de escribir, si `dev.jsonl` pasa de 5 MB, se renombra al primer `dev.oldN.jsonl` que no exista. Nunca se pisa un `.oldN` existente. Con varios procesos a la vez puede pasar que dos lo intenten: uno rota y el otro sigue en el archivo nuevo, sin perder líneas ni pisar archivos. Nada se borra.
- Un fallo al registrar nunca cambia el resultado del programa (se ignora en silencio).

### Continuidad

- `new`: `devlog/`, feature `dev-log`, `~/.unicorn/logs/`, flags de build. `replace`: `memory/sessions/trace.rs` y `memory/sessions-pace.jsonl` pasan a `devlog` (área `sessions`), y `dev-pace` queda solo con `AWAY_AFTER`. `extend`: los dos scripts de build y `Test-Rust`/`test_rust`. `preserve`: salida y códigos de salida de la CLI y del hook, formato de respuesta a cada agente, `stats`, `llama-server.log`, el build de release y `release.yml`.
- Compatibilidad: `breaking-approved` para `sessions-pace.jsonl` y el alcance de `dev-pace` (sin usuarios; el usuario pidió sin legacy). `required`: el binario sin features se comporta igual y no contiene nada de `devlog`.

## Aceptación general

- Sin flags (`./unicorn_build.ps1 --core`): correr el hook con un evento de ejemplo no crea `~/.unicorn/logs/`, y `out/unicorn.exe` no contiene la cadena `dev.jsonl`.
- Con `--debug`: el mismo hook deja en `dev.jsonl`, en orden, `start` → `input` → `event` → `decision` → `output` → `after` → `end`, con `pid`, `proc` y `ms`. Un evento `pre-tool` que no aplica deja `decision` con el motivo.
- Un panic con `dev-log` deja `panic` con el mensaje y archivo:línea, y stderr sigue igual.
- Con más de 5 MB rota a `dev.old1.jsonl`; con `dev.old1.jsonl` ya existente usa `dev.old2.jsonl`; nunca borra.
- `--package` con `--debug`, `--dev-log` o `--dev-pace` falla antes de compilar.
- Verificación global: `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings`, también con `--features dev-log,dev-pace`; `cargo test --workspace --locked`, sin y con esas features. Además, `./unicorn_build.ps1 --core --test` y `./unicorn_build.ps1 --core --debug`.

## Pasos

| Paso | Requiere | Estado |
|---|---|---|
| [01-devlog-nucleo](01-devlog-nucleo.md) | — | done |
| [02-cli-y-hook](02-cli-y-hook.md) | 01 | done |
| [03-sesiones](03-sesiones.md) | 01 | done |
| [04-engine-red-config](04-engine-red-config.md) | 01 | done |
| [05-scripts-de-build](05-scripts-de-build.md) | 01 | done |

## Verificación global (2026-12-09)

- `cargo fmt --all --check`: ok. `cargo clippy --workspace --all-targets --locked -- -D warnings`, sin features y con `unicorn-cli/dev-log,unicorn-cli/dev-pace`: ok.
- `cargo test --workspace --locked`: sin features, núcleo 570, CLI 32 + 14 y el resto ok; con `dev-log,dev-pace`, núcleo 579 y CLI 32 + 15, todo ok.
- Binarios: `--core` sin `dev.jsonl` ni nombres de evento y sin sufijo en `--version`; `--core --debug` con `+dev-log`; `--package` con flags de diagnóstico rechazado en los dos scripts. Hook de punta a punta con el binario `--debug` (ver paso 05).
- Continuidad: la salida al agente no cambia (los tests existentes del hook pasan sin tocar el JSON esperado); `release.yml` no cambia; `sessions-pace.jsonl` y `trace.rs` ya no existen (breaking aprobado).
- El checkout tenía otros cambios en paralelo, ajenos a este spec (`bench/`, `installer/`, `run/after/`, `config/mod.rs`, `sessions/edit.rs`, specs archivados). Las verificaciones corrieron sobre ese árbol combinado.
- Nota, fuera de alcance (Manager): `installer/state.go` `compareVersions` no entiende `0.5.10+dev-log` y la trata como la versión más vieja. No bloquea nada; un Manager externo mostraría la release como más nueva. Si molesta, cortar en `+` como ya corta en `-`.
- Pendiente (usuario): instalar un binario `--debug`, trabajar hasta que aparezca el aviso de Claude Code y buscar en `~/.unicorn/logs/dev.jsonl` el `pid` sin `end` o lento.

## Revisión de calidad (2026-12-09)

A pedido del usuario, antes de archivar. Sin cambios de contrato ni de la salida al agente:
- `devlog::error(&resultado)`: el texto del error (`{:#}`) que se repetía en 8 puntos de registro.
- `engine.rs`: lanzar y esperar el daemon pasa a `launch`; `Remote::connect` registra `connect` una sola vez, también cuando falla (antes, en dos ramas).
- `net.rs`: `retry` se registra solo si de verdad reintenta (antes también al rendirse, que ya queda como error en `fetch`).
- `hook.rs`: `post_tool_run` junta las dos salidas tempranas de `post-tool` con `?`.
- `config/layer.rs`: `load_files` registra y `parse_files`/`read_file` leen, sin el `and_then` anidado.
- `main.rs`: `version()` con `OnceLock` (con `dev-log` se armaba dos veces).
- Se mantiene `answer_kind`: deduce el tipo de respuesta del JSON (repite algo del formato de cada agente), pero es solo para leer el registro, tiene test y llevar el tipo desde cada productor complicaría `pre_tool`/`post_tool_answer`.
- Verificación: fmt ok; clippy sin y con `dev-log,dev-pace` ok; tests sin features (núcleo 570, CLI 32 + 14) y con ellas (núcleo 579, CLI 32 + 15), todo ok.

## Cierre (2026-12-09)

- Archivo autorizado por el usuario («Sí, archivalo»), después de la revisión de calidad. Verificación global y de la revisión: ok (arriba).
- Docs actualizadas: `.litespec/docs/estado.md`, `hook.md`, `benchmarks.md`, `memoria.md`, `fuentes.md`, `semantica.md`, `cli.md` y `AGENTS.md`. La revisión de calidad no cambió hechos documentados.
- Queda fuera, sin bloquear: la prueba real del aviso de Claude Code con un binario `--debug`, y `compareVersions` del Manager con `+dev-log`.
