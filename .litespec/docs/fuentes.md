# Fuentes externas (web y MCP)

Principio: Unicorn **nunca** sale a la red ni a otro MCP por su cuenta. Con `--web`/`--mcp` busca **solo** lo nombrado; para sumar lo local hay que pasar `--path`. Sin esos flags, todo es igual que antes.

## Código (`crates/unicorn-core/src/sources/`)

| Módulo | Qué hace |
|---|---|
| `mod.rs` | trait `Source` (`search`, `retrieve`, `read`, `tools`, `probe`, `purpose`) |
| `registry.rs` | `Registry`: registro, desactivadas, consulta en paralelo con timeout, `settle` (índice + fusión) |
| `merge.rs`, `rank.rs` | RRF entre fuentes con dedup por ref; BM25F título (2) + descripción (1) en cada lote |
| `net.rs`, `robots.rs` | `Client`/`SourceClient` (`ureq` + rustls): UA, limitador por fuente, backoff 429/`Retry-After`, tope de bytes y `robots.txt` (24 h) |
| `store.rs`, `store/documents.rs` | `~/.unicorn/tmp/sources.db`: caché con TTL, salud de cada fuente e índice de documentos (FTS5 trigram, LRU de 100 MB) |
| `config.rs` | `sources.toml` de usuario y de proyecto (el de proyecto pisa campo a campo) |
| `web/` | un `Spec` declarativo por fuente y un único `WebSource`; `reader.rs` hace `read` de URL |
| `mcp/` | `discover` (configs de los clientes), `client` (stdio con rmcp), `mapping` (heurística) |
| `extract.rs`, `read.rs` | HTML → Markdown liviano; `read` por secciones con `build_context` |

Los cimientos (`net`, `robots`, `web/`, `extract`) van detrás del feature `web`, activo por defecto. El cliente MCP, la config y el store no dependen de él.

## Modelo

- `Origin`: `Local{path,lines}` | `Web{source,url}` | `Mcp{server,id,url}`. En el JSON va aplanado con `"origin"`, en `schema_version` 2.
- Ref canónica: `path:a-b`, `web:<url normalizada>` o `mcp:<server>:<id>`. La usan la dedup, la memoria, el índice y `read`.
- En los resultados externos, el título va en `symbol` y la descripción en `content`. En `read`, la sección va como símbolo (`Doc > H2 > H3`).
- `SOURCES: local ✓2 · wikipedia ✓3 · jira ✗ timeout (2 indexados)`: un fallo de fuente nunca rompe la búsqueda.

## Fuentes web

wikipedia, stackoverflow, github (repos e issues; buscar código pide token), hackernews, arxiv (1 consulta cada 3 s), crates, npm, pypi (solo nombre exacto: no tiene API de búsqueda) y ddg (`html.duckduckgo.com`, best effort), todas sin key y activas por defecto. Además, `brave` (opcional, con API key; ver "Keys y Brave"). SearXNG se descartó porque exige un servidor propio. Límites verificados el 2026-11-29:

- Wikimedia: 200 consultas/min solo si el UA trae contacto; por eso el UA es `unicorn/<v> (+https://github.com/quiro90/unicorn)`.
- Stack Exchange: 300 consultas/día sin clave.
- GitHub: 10 búsquedas/min.
- HN Algolia: 10 000 consultas/h.

## MCP externos

- Solo stdio. Unicorn arranca el mismo comando que usa el cliente y le pasa `args` y `env` en memoria. El `env` nunca se guarda, se redacta en los errores y el hash de salud usa solo los nombres de las variables.
- Descubrimiento, en este orden: Claude Code (`.mcp.json` y luego los perfiles `~/.claude*`, con `projects.<ruta>` antes que lo global) > Codex > Cursor > Copilot > OpenCode > Gemini > Qwen > Antigravity. Se excluyen `unicorn`, los servidores apagados y los remotos ("remoto: solo stdio").
- `sources.toml` manda:
  - si define `mcp` (aunque vacío), solo se ofrecen esos servidores;
  - una entrada `[mcp.x]` sin `command` toma la definición del cliente;
  - si no define `mcp`, se ofrecen todos los servidores stdio descubiertos.
- Mapeo general:
  - herramienta de búsqueda: `search`, luego `query`, luego `find`, con un string requerido;
  - herramienta de lectura: `get`, luego `read`, luego `fetch`;
  - campos: title/name/summary/key, id/key/number, url/html_url/link, description/body/snippet;
  - `[mcp.x.mapping]` puede corregirlo.
- Salud: un fallo de arranque o una respuesta de auth desactivan la fuente; 3 timeouts seguidos, también. Se reactiva con `unicorn sources --refresh` o si cambia la definición.

## Keys y Brave

- `sources/keys.rs`: `resolve_key(store, id)` mira primero la variable de entorno `id` y después el almacén del SO (`keyring` 4 + `keyring-core`). Un error equivale a "sin key". Rust solo lee.
- Formato compatible con `go-keyring Set("unicorn", id, key)`:
  - Windows: target `unicorn:<id>`, blob en UTF-8;
  - macOS: servicio `unicorn`, cuenta `<id>`, prefijo `go-keyring-base64:`;
  - Linux: atributos `service`/`username`.
- `[keys] brave = "UNICORN_KEY_BRAVE"` en `sources.toml` (solo el id); `key:ID` en `[mcp.x.env]`.
- `brave` (`/res/v1/web/search` + `X-Subscription-Token`) solo se registra con key, y un 401/403 la desactiva ("key inválida"). La key no entra en la URL, la caché, `robots.txt` ni `sources.db`.
- Con `UNICORN_HOME` (tests), el almacén es en memoria.

## Seguridad

- `sources/guard.rs`: `GuardedResolver` sobre el `Resolver` de ureq rechaza loopback, redes privadas, link-local, CGNAT, multicast y ULA; la IP verificada es la que se usa (sin rebinding).
- Redirects manuales (máximo 5), revisando en cada salto esquema, credenciales, IP y `robots.txt`. Sin proxy.
- Solo contenido textual (`Page.content_type`).
- Los tests liberan loopback con `Client::with_loopback` o con la feature `test-loopback` (solo como dev-dependency).
- MCP de solo lectura: `mapping.rs` excluye 19 verbos de escritura y `readOnlyHint=false`/`destructiveHint=true`. Una herramienta de escritura fijada en `sources.toml` da error.
- `mcp/expand.rs` expande `${VAR}`, `${VAR:-x}` y `${env:VAR}`; con `${input:…}`, el servidor queda desactivado. El hash de salud usa la definición sin expandir.
- `sources.db` lleva versión de esquema (`PRAGMA user_version`); si no coincide, se recrea.

## Límites por defecto

10 candidatos por fuente, 5 s de timeout por fuente (`limits.timeout_s`), 1 MB por página (`limits.page_bytes`) y caché de 1 h. El idioma es el del SO (`sys-locale`) o el que fije `language`.

## Tamaño del binario

Release en Windows, sin embeddings: base de 18,8 MB; **25,3 MB con `web`** (+35 %) y 22,2 MB sin `web` (+18 %; el cliente MCP, el store y `keyring` están siempre). Detalle en [unicorn-sources, paso 09](../archived/2611291412-unicorn-sources/09-cierre.md).

## Sin verificar

- Las APIs reales: todo se probó con fixtures y servidores en 127.0.0.1.
- El límite de crates.io y los términos de DDG para acceso automatizado.
- MCP reales y el primer arranque vía `npx` (puede pasar los 5 s).
- Los builds de Linux y macOS con `keyring` (en Windows, escribir con Go y leer con Rust contra el Credential Manager real quedó verificado el 2026-11-29 con una key de prueba: lee el mismo valor y, tras borrarla, `None`; ver [unicorn-context-eval, paso 09](../archived/2611292342-unicorn-context-eval/09-cierre.md)).
- En Windows, los procesos nietos de un MCP pueden sobrevivir al cierre.
