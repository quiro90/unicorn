# unicorn-sources: búsqueda en fuentes web y en otros MCP

**Estado:** done. Cerrado el 2026-11-29 con autorización del usuario para archivar. Verificación global en verde.

**Documentación viva:**
- `.litespec/docs/fuentes.md` (nueva);
- `cli.md`, `busqueda.md`, `instalador.md` y `semantica.md`;
- `index.md` (enlace e historia);
- `README.md`/`README.ES.md` y `skills/unicorn/SKILL.md`.

**Limitaciones conocidas:**
- no se probó contra los servicios reales ni contra MCP reales;
- no se probó la interop de keys Go/Rust contra el almacén real;
- no se probaron los builds de Linux y macOS (los cubre el CI);
- el límite de crates.io y los términos de DDG no están verificados.
**Pedido:** [prompt-unicorn-sources.md](../../prompt-unicorn-sources.md) (usuario, 2026-11-29). Lo que dice ese archivo es la base acordada; aquí solo se guardan hallazgos, recomendaciones y decisiones.

## Objetivo

`unicorn search` puede buscar en fuentes web públicas (`--web`) y en servidores MCP externos (`--mcp`), además de en local. Los resultados salen con el mismo modelo: ranking único, presupuesto de tokens, `COVERAGE`, `LOW`/`CUT`, `--offset` y memoria. Además, `unicorn read <ref>` devuelve solo las secciones relevantes de un resultado externo. Sin `--web` ni `--mcp`, nada sale a la red.

**Continuidad:** `extend` en `search`, `status`, la skill, el MCP de Unicorn y el instalador; `new` en las fuentes web, el cliente MCP, `read` y `sources.toml`; `replace` en la identidad del resultado (`Candidate`/`Fragment` dejan de ser solo `path:a-b`). **Compatibilidad:** `not-applicable`, porque no hay nada publicado. Se sube `schema_version` del JSON sin mantener el formato anterior.

## Hechos verificados (código, 2026-11-29)

- `Query` (`model.rs`) tiene `paths: Vec<PathBuf>` con `["."]` por defecto. `retrieve(q)` → `Retrieved { ranked: Vec<Ranked> }` → `build_context(q, r)` → `Response`. `Candidate` y `Fragment` se identifican por `path` + líneas.
- `fuse::rrf(n, &[Signal])` ya existe (K 60) y lo usan el grafo y la vía semántica.
- `Memory::open` toma su clave de `serde_json(Query)` + cwd + sesión. `list_hash` usa `path:a-b`, así que cualquier campo nuevo de `Query` entra solo en la clave.
- MCP (`mcp.rs`): `Params` → argv → clap → `run(Cli)`. El esquema de las herramientas se arma al arrancar (`tools(engine, modes)`). Ese mismo patrón sirve para `web`/`mcp`.
- `rmcp` 3.12 con `server` + `transport-io`. Ser cliente pide `client` + `transport-child-process` (stdio). HTTP con token pide `transport-streamable-http-client-reqwest`, que trae reqwest/hyper. `tokio` está solo con `rt`.
- Hoy no existe ningún comando `read`: la IA lee los archivos locales con sus propias herramientas.

## Fuentes web: verificación (2026-11-29)

| Fuente | Acceso sin clave | Límite oficial | Notas |
|---|---|---|---|
| Wikipedia (Action/REST API) | sí | 200/min con User-Agent válido; 10/min sin él; máx. 3 en paralelo; respetar `Retry-After` en 429 (si no viene, ≥5 s) | El User-Agent **tiene que llevar contacto** (URL o email). Límites nuevos de 2026 y "sujetos a cambio". [Rate limits](https://www.mediawiki.org/wiki/Wikimedia_APIs/Rate_limits), [Access policy](https://www.mediawiki.org/wiki/Wikimedia_APIs/Access_policy) |
| Stack Exchange API | sí | 300/día por IP (10 000 con clave); respetar el campo `backoff` | Contenido CC BY-SA: hay que citar el enlace. Cifras tomadas de guías externas: falta confirmarlas con la doc oficial. |
| GitHub Search API | sí | 10/min sin autenticar | **La búsqueda de código pide token.** Sin token solo hay repos, issues y commits. [Rate limits](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api) |
| Hacker News (Algolia) | sí | 10 000/h por IP | [HN Search API](https://hn.algolia.com/api) |
| arXiv | sí | 1 petición cada 3 s, una conexión | [ToU](https://info.arxiv.org/help/api/tou.html) |
| DuckDuckGo HTML | no es API | `html.duckduckgo.com/robots.txt`: `Allow: /`; `duckduckgo.com/robots.txt` prohíbe `/html` y `/lite` | Los términos para acceso automatizado no se pudieron verificar. Puede romperse o bloquearse sin aviso. |
| crates.io / npm / PyPI | — | sin verificar (la página de crates.io no se pudo extraer) | PyPI no tiene API de búsqueda. |

**Consecuencia para el User-Agent:** uno genérico y sin contacto cae al cupo de 10/min de Wikimedia. Propuesta: `unicorn/<versión> (+<URL del repositorio>)`. Es la URL del proyecto, sin datos de la persona.

## Diseño recomendado (base para Propose; el acuerdo de abajo tiene prioridad)

- **Modelo:** `Candidate`/`Fragment` llevan un `Origin`: `Local { path, lines }` | `Web { source, url }` | `Mcp { server, id, url? }`. El render compact y el JSON salen de ahí. La memoria y la dedup usan la ref canónica (`web:<url>`, `mcp:<server>:<id>`).
- **Trait `Source`:** `search(&SourceQuery) -> SourceResult` y `read(&Ref) -> Document`. Local envuelve el `retrieve` actual. Web y MCP producen candidatos título + descripción, y se puntúan con BM25F sobre esos dos campos dentro del lote de cada fuente.
- **Fusión:** con una sola fuente, el score de siempre. Con varias, RRF entre las listas de cada fuente y un score normalizado de 0 a 1 para `high`/`medium` y `LOW`/`CUT`. Las fuentes se consultan en paralelo, con su timeout cada una, y la línea `SOURCES` sale siempre que haya alguna fuente externa.
- **HTTP:** `ureq` 3 + rustls (síncrono y liviano) y un extractor de HTML ligero, detrás del feature `web`. Si se admite MCP por HTTP, entra reqwest a través de rmcp. En ese caso conviene usar reqwest para todo y no tener dos clientes HTTP.
- **Caché:** `~/.unicorn/tmp/sources.db` (SQLite, que ya es dependencia), con clave fuente + consulta y TTL. Así repetir una búsqueda (memoria/offset) no vuelve a salir a la red.
- **`read`:** acepta web, MCP y archivos locales (acuerdo 9). Los fragmentos se arman con `chunk.rs` (por encabezados) y pasan por el constructor de contexto con `--query`.
- **HTTP:** como el MCP es solo stdio, no entra reqwest; basta con `ureq` + rustls.
- **Seguridad:** la salida externa va marcada como dato citado. Nunca se interpretan instrucciones del contenido.

## Acuerdo de Explore (usuario, 2026-11-29): confirmado

1. **Fuentes web:** todas en esta fase. Wikipedia, Stack Exchange, GitHub (repos, issues y commits; el código pide token), Hacker News, arXiv, crates.io, npm, PyPI (solo por nombre exacto: no tiene API de búsqueda) y DuckDuckGo HTML (best effort). El uso esperado es de pocas consultas. Si una falla, se informa en `SOURCES` y se sigue con las demás.
2. **MCP externos, "lo que se pueda":** Unicorn no maneja ni pide tokens y nunca inicia logins ni abre el navegador. Arranca el mismo servidor con la definición que ya existe (comando, args y `env`, que se pasan tal cual al proceso sin guardarse ni mostrarse). Funciona con servidores stdio cuya autenticación ya está resuelta (env, login de su CLI o caché propia como `mcp-remote`). Los conectores remotos cuyo OAuth guarda el cliente quedan como no disponibles.
3. **Origen de los servidores:** la config de los clientes y `sources.toml` (usuario y proyecto, con prioridad del proyecto y luego de `sources.toml`). **Caché de salud:** si un servidor falla al arrancar o pide autenticación, se desactiva; con 3 timeouts seguidos, también. Mientras esté desactivado no se menciona a la IA, hasta que cambie su definición o se corra `unicorn sources --refresh`.
4. **Mapeo MCP:** el más general posible (herramienta con "search" en el nombre y un parámetro de texto; título, id, URL y descripción por heurística sobre el JSON). La IA decide qué le sirve. `sources.toml` permite corregirlo.
5. **Alcance:** todo en este cambio, por pasos, incluida la indexación persistente y buscable (SQLite + FTS) de lo traído de fuentes externas.
6. **Límites:** sin tope de fuentes por llamada; hasta 10 candidatos (título y descripción) por fuente; timeout de 5 s por fuente; la salida final se recorta con el presupuesto actual.
7. **Idioma/región:** el del sistema operativo por defecto, configurable en `sources.toml`.
8. **Descubrimiento:** las fuentes web vienen preseteadas en el binario; el instalador elige las activas. La skill y la descripción de `search` del MCP listan solo las activas, cada una con una línea de "para qué sirve". `unicorn sources` las muestra, con un resumen en `status`.
9. **`read` unificado:** `unicorn read <web:url | mcp:server:id | archivo local> --query "..."` (también como herramienta MCP). Limpia JS, estilos y navegación, deja el texto legible (título, encabezados, párrafos y código, al estilo RSS) y devuelve solo las secciones relevantes con referencia citable, dentro del presupuesto. Respeta `robots.txt`, tiene tamaño máximo y caché. Una página que necesita JS se informa como vacía, sin navegador headless.
10. **User-Agent:** `unicorn/<versión> (+<URL del repositorio>)`: contacto del proyecto, sin datos de la persona.

### Revisión del acuerdo (usuario, 2026-11-29, después de Apply 01–08)

11. **Keys seguras:** se guardan en el almacén seguro del SO (Windows Credential Manager, macOS Keychain, Linux Secret Service) con el id `UNICORN_KEY_<NOMBRE>`. `sources.toml` solo lleva la referencia y su propósito (`[keys] brave = "UNICORN_KEY_BRAVE"`). Para resolverla se mira primero una variable de entorno con ese nombre y después el almacén. Una key nunca va a disco, a logs ni a la salida. Los MCP pueden referenciar keys con `[mcp.x.env] VAR = "key:UNICORN_KEY_X"`. Rust (`keyring`) y Go (`zalando/go-keyring`) usan la misma entrada.
12. **Brave Search:** fuente opcional, activa solo si su key se resuelve. Requiere tarjeta: USD 5/mes de crédito, unas 1 000 búsquedas. Sin key, no hay acceso. SearXNG queda **descartado**, porque exige un servidor propio.
13. **Instalador simplificado:** las fuentes web gratuitas quedan siempre activas, sin lista para elegir. Hay solo dos preguntas:
    - "¿Usar tus otros MCP como fuentes?" (sí: todos los stdio descubiertos; no: `[mcp]` vacío);
    - "¿Activar Brave?" (pide la key sin mostrarla y la guarda en el almacén).
    Al final se muestra un resumen de las fuentes. La skill no nombra servidores MCP. Las instrucciones del MCP de Unicorn listan al arrancar lo que puede usar o intentar.
14. **Exclusiones de seguridad** (no de contenido):
    - `read` y la red rechazan loopback, redes privadas y link-local, también tras cada redirect;
    - solo `http/https`, sin credenciales en la URL;
    - solo contenido de texto;
    - los MCP nunca usan herramientas de escritura (`create`, `update`, `delete`, `send`, `post`, `write`…).
15. **Bug:** en las configs de los clientes se expanden `${VAR}`, `${VAR:-x}` y `${env:VAR}`; con `${input:…}` el servidor queda desactivado ("requiere input interactivo").

La implementación de 10–12 y la reapertura de 09 están autorizadas, igual que la descarga de `keyring` (crates.io) y `zalando/go-keyring` (Go proxy).

**Autorizaciones:** Propose sí. **Apply de los pasos 01–09: autorizado (usuario, 2026-11-29)**, con código prolijo, sin repetición, ordenado y sin retrocompatibilidad. **Descargas** de crates.io (ureq/rustls/ring/webpki-roots, scraper/html5ever, quick-xml, sys-locale y las features client/child-process de rmcp, unos 10–12 MB) y **compilaciones largas: autorizadas**. Sin commit ni push.

## Pasos

| ID | Paso | Prerrequisitos | Estado |
|---|---|---|---|
| 01 | [Modelo de origen y fusión](01-modelo-y-fusion.md) | — | done |
| 02 | [Red, caché y `sources.toml`](02-red-cache-config.md) | — | done |
| 03 | [Fuentes web](03-fuentes-web.md) | 01, 02 | done |
| 04 | [MCP externos](04-cliente-mcp.md) | 01, 02 | done |
| 05 | [`read`](05-read.md) | 01, 02, 04 | done |
| 06 | [Índice externo](06-indice-externo.md) | 03, 04, 05 | done |
| 07 | [CLI `sources`, MCP de Unicorn y skill](07-superficie-ia.md) | 03, 04, 05 | done |
| 08 | [Instalador](08-instalador.md) | 07 | done |
| 10 | [Seguridad de red, MCP de solo lectura y `${VAR}`](10-seguridad-y-expansion.md) | 04, 05 | done |
| 11 | [Keys seguras y Brave](11-keys-y-brave.md) | 03, 04, 10 | done |
| 12 | [Instalador simplificado](12-instalador-simple.md) | 08, 11 | done |
| 09 | [Docs, tamaño y verificación](09-cierre.md) | 01–08, 10–12 | done |

Supuestos por confirmar al implementar: el límite de crates.io (1/s) y los términos de DuckDuckGo para acceso automatizado. Ninguno de los dos bloquea: si fallan, la fuente se informa como `✗`.

## Verificación global

**Resultado (2026-11-29, después de la revisión 10–12):** todo en verde, incluido clippy con `--features embeddings` (libclang en `target/native-tools/clang/native`). Listo para `litespec-archive`. Checks opcionales del usuario: escribir la key con Go (instalador) y leerla con Rust contra el almacén real, y los builds de Linux y macOS (CI). La evidencia por paso está en cada archivo. Sin probar contra servicios reales ni MCP reales (por diseño: los tests son sin red). Siguiente: el usuario corre el check de embeddings y luego `litespec-archive`.

`cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings` (también con `--features embeddings`); `cargo test --workspace` sin red (servidor HTTP local, fixtures y servidor MCP falso por stdio); `go vet ./... && go test ./...` en `installer/`; tamaño del binario antes y después de `web`.
