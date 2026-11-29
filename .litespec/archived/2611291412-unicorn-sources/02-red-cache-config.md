# 02 · Red responsable, caché y `sources.toml`

Execution: medium

**Resultado:** una capa HTTP y de estado compartida por todas las fuentes externas, probada sin red.

## Decisiones
- Feature de Cargo `web` (activo por defecto, así el CI lo compila y lo prueba): `ureq` 3 + rustls. El MCP es solo stdio, así que no entra reqwest. El tamaño del binario se mide en el paso 09.
- Un solo User-Agent: `unicorn/<versión> (+<URL del repositorio>)`. Solo se envía la consulta. Sin cookies.
- Limitador por fuente: intervalo mínimo entre llamadas (arXiv 3 s, Wikimedia ≤3 en paralelo…), timeout de conexión y de lectura, tope de bytes, backoff en 429 (respeta `Retry-After`; si no viene, ≥5 s exponencial) y el campo `backoff` de Stack Exchange.
- `robots.txt`: se baja una vez por host, se cachea y se aplica a cada URL que se pide.
- Estado en `~/.unicorn/tmp/sources.db` (SQLite): caché de respuestas (clave fuente + petición, con TTL) y salud de cada fuente (`ok`/`disabled`, motivo, timeouts seguidos y hash de la definición). Una fuente desactivada no se ofrece hasta que cambie su hash o se corra `unicorn sources --refresh`.
- `sources.toml` es nuevo (`~/.unicorn/sources.toml` y `.unicorn/sources.toml`; el del proyecto gana): fuentes web activas, idioma/región (por defecto el del SO: `LC_ALL`/`LANG` en Unix y el locale de usuario en Windows), límites (10 candidatos y 5 s por fuente, 1 MB por página), servidores MCP y su mapeo.

## Tareas
- [ ] Cliente HTTP con UA, limitador, backoff, tope de bytes y `robots.txt`.
- [ ] `sources.db` (caché con TTL y salud), con la ruta en `index::temp_state_dir`.
- [ ] Parser de `sources.toml`, la fusión usuario/proyecto y la detección del idioma del SO.
- [ ] Tests con un servidor HTTP local (`std::net::TcpListener` en un hilo): 429 con `Retry-After`, timeout, `robots.txt` que bloquea, acierto de caché sin segunda petición y truncado por tamaño.

**Hecho (2026-11-29).** Executed: executor; corrections: 0.
- Evidencia: fmt, clippy `-D warnings` (con y sin `--no-default-features`) y `cargo test --workspace` en verde (core 177). Los tests de red usan solo 127.0.0.1 (`net_tests.rs`: 429/`Retry-After`, timeout, robots bloquea, caché sin segunda petición, truncado, UA, `defer`).
- Dependencias: `ureq` 3.5.2 (rustls + gzip) y `sys-locale` 0.3.2, detrás de `web` (activo por defecto; la CLI lo propaga con `unicorn-core` `default-features = false`).
- API (`unicorn_core::sources`):
  - `Client::new(Arc<Store>)` → `.source(name, Policy)` → `SourceClient::get(url) -> Page` y `defer(Duration)`.
  - `Policy::new(&Limits)` con `min_interval`, `max_parallel`, `cache_ttl`…; los errores son `NetError` (se obtienen con `downcast_ref`).
  - `Store::open_default()`: caché (`cache_get`/`cache_put`) y salud (`is_available`, `record_ok`, `record_timeout`, `disable`, `refresh`, `MAX_TIMEOUTS` 3, `definition_hash`).
  - `SourcesConfig::load(start)` → `{ language, web: Option<Vec>, limits, mcp: BTreeMap<String, McpServer{command,args,env,mapping}> }`. El proyecto pisa al usuario campo a campo.
- `robots.txt`: se cachea 24 h; un 4xx equivale a sin reglas; un 5xx o un fallo de red rechazan la descarga.

Docs: fuentes.md — HTTP con `ureq`+rustls detrás de `web`; User-Agent `unicorn/<v> (+repo)`; caché y salud en `~/.unicorn/tmp/sources.db`; `sources.toml` de usuario (home de instalación o `~/.unicorn`) y de proyecto (`.unicorn/`, con prioridad).

## Aceptación
- Los tests no abren ningún socket fuera de `127.0.0.1`.
- Una segunda petición igual dentro del TTL no llega al servidor de prueba.
- Una URL bloqueada por `robots.txt` da un error claro y no se descarga.
