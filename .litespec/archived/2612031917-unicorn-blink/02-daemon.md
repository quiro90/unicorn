# 02 Daemon de embeddings

**Estado:** done (2026-12-03).

**Resultado:** el mismo binario `unicorn`, en modo `unicorn engine`, queda vivo unos minutos con los modelos Blink cargados; las consultas le piden vectores en vez de cargar los modelos. Una sola instancia, se cierra solo, y la salida es idéntica con daemon o sin él.

## Contrato

- **Prerrequisito:** los dos modelos Blink y su carga en `neural.rs` (paso 01).
- **Mismo binario, solo vectores:** subcomando interno `unicorn engine` (oculto; no está en la skill ni en `--help` de la IA). Recibe `(modelo: code|text, textos)` y devuelve vectores. No busca, no lee archivos, no ejecuta herramientas: la búsqueda depende del contexto de quien llama (carpeta, entorno, herramienta real, permisos, hooks) y queda en el proceso de la IA. La caché `semantic.db` sigue del lado del cliente.
- **Núcleo sin CLI:** el servidor y el cliente viven en `unicorn-core` (módulo nuevo, por ejemplo `engine.rs`); la CLI solo agrega el subcomando. El endpoint se deriva de `UNICORN_HOME`/`installation_home()` para que los tests no toquen el estado real.
- **Canal local, por usuario:** socket de dominio Unix en Linux y macOS (dentro de `<home>`, en una carpeta solo del usuario; ojo con el límite de ~104 caracteres de la ruta en macOS) y named pipe en Windows (nombre derivado del home, acceso solo del usuario). Nunca red. **Supuesto:** una crate de canal local multiplataforma (por ejemplo `interprocess`) simplifica; sumarla solo con permiso, si no, implementación propia mínima.
- **Instancia única:** el canal hace de candado. El cliente intenta conectarse; si no hay nadie, lanza `unicorn engine` en segundo plano (sin ventana en Windows, desacoplado de la consola) y se conecta cuando está listo. Si dos clientes lo lanzan a la vez, el segundo daemon no puede tomar el canal y termina; los dos clientes usan el primero. En Unix, un socket huérfano (tras un corte) se borra solo si nadie responde en él.
- **Primera consulta:** espera al daemon que lanzó (hasta el plazo de carga). Motivo: cargar en el proceso y además en el daemon duplicaría memoria y tiempo. Si no llega a estar listo, carga en el proceso.
- **Vida:** `engine_idle_minutes` en `<home>/config.toml` (junto a `semantic_candidates` y `semantic_timeout_s`): entero, por defecto **2**, máximo **10** (más es error de configuración), `0` = sin daemon. Cada pedido renueva el plazo; sin pedidos durante el plazo, el daemon termina. Los tests inyectan una duración corta.
- **Modelos en el daemon:** cada uno se carga la primera vez que se le pide y los dos quedan en memoria hasta que el daemon termina.
- **Versión:** cada pedido lleva la versión del binario; si no coincide, el daemon termina y el cliente sigue como en la primera consulta. Así una actualización nunca usa un daemon viejo.
- **Respaldo:** si el canal falla, el agente bloquea procesos de fondo o sockets (sandbox de Codex u otros), el daemon se cae o responde mal, el cliente calcula en el proceso. Nunca falla una búsqueda por el daemon y la salida no cambia.
- **Instalador** (`installer/`): antes de copiar el binario nuevo y al desinstalar, cierra el daemon (pedido de cierre por el canal; si no responde, terminar el proceso `unicorn engine` del home). En Windows es obligatorio: el binario en uso no se puede pisar. Con `environment` inyectado para los tests.
- **`admin status`:** muestra el daemon (`ENGINE: running (pid, modelos cargados, se cierra en N s)`, `ENGINE: stopped` u `ENGINE: off`).
- **Seguridad:** solo el usuario accede al canal; sin red; los textos recibidos son datos.

## Tareas

- [x] Medición previa: 2 o 3 consultas (código, prosa, web) con `engine_idle_minutes = 0`, primera y segunda vez, tiempos anotados.
- [x] Protocolo (pedido con versión, modelo y textos; respuesta con vectores o error; pedido de cierre) y servidor con plazo renovable.
- [x] Cliente con conexión, lanzamiento, espera, versión y respaldo en el proceso; enchufado en `neural.rs` donde hoy se carga el modelo.
- [x] Canal en Windows (named pipe) y Unix (socket), con instancia única y socket huérfano.
- [x] `engine_idle_minutes` en `Config` (0–10, por defecto 2) con tests de valores.
- [x] Subcomando `unicorn engine` en `unicorn-cli`.
- [x] Instalador: cerrar el daemon antes de actualizar y al desinstalar; tests.
- [x] `admin status` con el estado del daemon.
- [x] Tests: dos lanzamientos simultáneos dejan un solo daemon; se cierra al vencer el plazo; un pedido renueva el plazo; versión distinta → termina y el cliente responde igual; sin canal → mismo resultado en el proceso; `0` no lanza nada; vectores del daemon iguales a los del proceso.
- [x] Medición posterior con daemon (mismas consultas) y anotar en `bench-dev/blink.md` (sección "daemon").

## Aceptación

- Con `engine_idle_minutes = 2`: la segunda consulta no carga modelos (se ve en `admin status` y en el tiempo); a los 2 minutos sin uso no hay proceso `unicorn engine`.
- Nunca hay dos daemons del mismo usuario.
- La salida de las consultas del juego es idéntica byte a byte con y sin daemon.
- `engine_idle_minutes = 11` es un error de configuración claro; `0` no deja procesos.
- Instalar encima con el daemon vivo funciona en Windows (prueba a mano del usuario).

## Hecho

- `engine.rs` (nuevo, en el núcleo): protocolo (`u32` + JSON, vectores en `f32` LE), `serve` (aceptación sin bloqueo cada 20 ms, un hilo por conexión, modelos perezosos compartidos, cierre por plazo sin uso, `Stop` u otro binario), `Remote` (`EmbedEngine` del lado del cliente, con el mismo `model_id` que el modelo local: la caché se comparte), `status`, `stop`, `spawn_daemon`, `build_id` (versión + tamaño y fecha del ejecutable).
- **Canal:** crate `interprocess` 2 (permiso del usuario). Windows: named pipe `unicorn-engine-<hash del home>` con `FIRST_PIPE_INSTANCE` (instancia única) y `PIPE_REJECT_REMOTE_CLIENTS`. Unix: `<home>/run/engine.sock` en una carpeta 0700; un socket huérfano se borra si nadie responde.
- **Topes:** los named pipes no admiten tiempos de espera: cada pedido corre en un hilo con tope de 20 s (`engine::call`); si vence, la consulta carga el modelo en su proceso.
- **Windows:** `spawn_daemon` lanza sin ventana, en su grupo y fuera del job si se puede, con las manijas estándar no heredables mientras lanza (`PrivateStdHandles`, con `windows-sys` 0.61, que ya estaba en el árbol): si no, quien lee la salida de unicorn esperaba al daemon.
- `neural.rs`: `engine_idle_minutes` (por defecto 2, máximo 10, 0 = sin daemon; `Config::engine_idle`), `Engines::installed` usa `Remote` y si falla carga en el proceso, `run_daemon`, `stop_daemon`, `engine_status` (`ENGINE: running (pid, models, closes in N s)` / `stopped` / `off`).
- CLI: `unicorn engine [--stop]` oculto; `admin status` con la línea `ENGINE:`.
- Instalador: `environment.stopEngine` (corre `<home>/bin/unicorn engine --stop`) antes de escribir el binario y antes de borrar `<home>`.
- Tests: 5 del daemon (vectores iguales al motor y una sola carga, segundo daemon que termina, plazo renovado por cada pedido y cierre, otro binario, sin daemon falla rápido), config 0/10/11, instalador (`TestInstallAndUninstallStopTheEngineFirst`).
- **Medición** en [bench-dev/blink.md](../../docs/bench-dev/blink.md#daemon-de-embeddings-2026-12-03-paso-02): salidas idénticas; prosa y web ~0,85 s → ~0,1 s; la primera consulta cuesta como sin daemon.
- Checks: `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`, `cargo test --workspace` (280 del núcleo), `gofmt`, `go vet`, `go test` en verde.
- Pendiente (usuario): instalar encima con el daemon vivo en Windows; Linux y macOS sin probar a mano (los tests del canal corren en el CI de los 3 sistemas).

Docs: semantica (daemon: mismo binario, solo vectores, instancia única, vida, `engine_idle_minutes`, respaldo, herencia de manijas en Windows); instalador (cierre del daemon al actualizar y desinstalar); cli (`unicorn engine`, línea `ENGINE:`).
