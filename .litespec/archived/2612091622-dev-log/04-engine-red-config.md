# 04 · Engine, red y configuración

Estado: **done**. Requiere: 01 (`dev_log!`).

## Resultado

Con `dev-log` se ve cuándo el engine (daemon de embeddings) no responde, se lanza o se cae a lo léxico; qué pedidos de red fallan o tardan; y si `unicorn.toml` no se pudo leer. Son las causas probables de lentitud o de resultados raros que no se ven en la salida.

## Puntos de registro (un solo borde por responsabilidad)

- **Engine** (`unicorn-core/src/engine.rs`):
  - `Remote::connect`: conectó, lanzó el daemon o falló, con los ms de espera y el error.
  - `spawn_daemon`: ok o error.
  - `serve`: inicio, fin, versión distinta (`build_id`) y error por conexión.
- **Neural** (`unicorn-core/src/neural.rs`): cuando `retrieve` o `similarities` siguen sin embeddings porque el engine no respondió (`fallback` con motivo). Se registra solo donde se toma esa decisión.
- **Red** (`unicorn-core/src/sources/net.rs`, el cliente `Client`): un evento por pedido, con host, ruta, estado, ms, bytes y error, más los aciertos de caché si el cliente los decide. No se registran encabezados: llevan claves y no ayudan a diagnosticar. El `id` de la clave sí, si está.
- **Config** (`unicorn-core/src/config/layer.rs`): un archivo `unicorn.toml` que no se pudo leer o parsear, con la ruta y el error. Hoy la capa sigue con lo que tiene; eso no cambia.

## Decisiones locales

- Si un punto ya devuelve `Result`, se registra donde se resuelve el error, no en cada `?` intermedio.
- Ubicaciones exactas (`serve`, `fallback`, carga de capas): confirmarlas al implementar. Este paso nombra el borde, no la línea.

## Tareas

- [x] Eventos de engine, neural, red y config.
- [x] Tests con `dev-log`: conexión a un endpoint inexistente con `no_spawn` (ver los tests de `engine.rs`) deja `connect` con error. Pedido a un servidor en 127.0.0.1 (`test-loopback`) deja `net` con estado y ms. Un `unicorn.toml` inválido en una carpeta temporal deja `config`.
- [x] Docs: `fuentes.md`, `semantica.md` y `cli.md` › una línea cada una con qué registra `dev-log`.

## Aceptación

- Requeridos: `cargo test --workspace --features dev-log`; clippy sin y con la feature.

## Resultados

- `engine.rs`: cliente: `call` (tipo de pedido con `Request::kind`, ms y error; es el único camino al daemon), `spawn` (en `launch`, que lanza el daemon y lo espera) y `connect` (modelo, ms, error; uno solo por intento, también si falla) en `Remote::connect`. Daemon: `serve` (`listening`/`already_running`), `exit` (`stop`/`idle`/`accept_error`), `handled` (ms, pedido y error; `Server::handle` devuelve el tipo de pedido), `load` (modelo, ms, error) y `other_build`.
- `neural.rs`: `in_process` (en `Engines::installed`, cuando no hubo daemon o no respondió: modelo, ms, error) y `lexical_only` (en `retrieve`, donde se decide seguir sin embeddings).
- `sources/net.rs`: `fetch` pasa a ser el único punto de registro (fuente, método, URL, ms, `cached`, bytes, `truncated`, error) y delega en `fetch_page`. `request` registra `retry` (estado, intento, espera) solo cuando de verdad reintenta. Sin encabezados.
- `config/layer.rs`: `load_from` y `load_user` usan un solo `load_files` (antes cada uno leía los archivos por su cuenta), que registra `config invalid` con las rutas y el error.
- Tests con `devlog::capture::events`: `with_dev_log_the_client_leaves_its_calls` (falla `call`, `spawn` y `connect` con el mismo error; con daemon, `connect` sin error), `with_dev_log_each_fetch_is_logged_without_its_headers` (dos `fetch`, el segundo de caché, y la clave nunca aparece) y `with_dev_log_an_unreadable_config_is_logged`. `cargo test -p unicorn-core --lib --features dev-log with_dev_log`: 4 ok. Clippy del workspace sin features y con `dev-log,dev-pace`: ok.
- El test de `net` usa `Client::with_loopback(…, true)` de `net_tests.rs`: no necesita `test-loopback`.

Docs: semantica.md, fuentes.md y cli.md — eventos de `engine`/`neural`, `net fetch`/`retry` (sin encabezados), `process`/`run` y `config invalid` (`Config::load_files` es el único lector de capas).
