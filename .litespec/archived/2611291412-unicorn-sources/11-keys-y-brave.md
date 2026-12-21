# 11 · Keys seguras y Brave Search

Execution: medium | review: una key nunca se escribe en disco, logs, salida, caché ni índice

**Prerrequisitos:** 03 (`web/` con `Spec`), 04 (`mcp/`) y 10 (`net.rs` endurecido).

**Resultado:** las keys viven en el almacén seguro del SO y se referencian por id. `--web brave` funciona cuando la key existe, y un MCP puede tomar su token de una key de Unicorn.

## Decisiones
- Módulo nuevo `sources/keys.rs`: trait `KeyStore` (`get(id) -> Result<Option<String>>`) con dos implementaciones:
  - `OsKeyStore`: crate `keyring` (Windows Credential Manager, macOS Keychain, Linux Secret Service), servicio `unicorn`, cuenta = id (`UNICORN_KEY_BRAVE`). El target/servicio tiene que coincidir con lo que escribe `zalando/go-keyring` en el paso 12: verificá en el código de ambas bibliotecas cómo arman el nombre de la credencial en Windows y fijalo explícitamente (por ejemplo `Entry::new_with_target`). Documentá el formato en este paso.
  - `MemoryKeyStore` para los tests: nunca se toca el almacén real en `cargo test`.
- Resolución de `resolve(id)`: primero una variable de entorno con ese nombre y después el almacén. Un almacén no disponible (Linux sin Secret Service) no es error: se trata como "sin key".
- `sources.toml`:
  ```toml
  [keys]
  brave = "UNICORN_KEY_BRAVE"   # API key de Brave Search, en el almacén seguro del SO
  ```
  Además, `[mcp.x.env] VAR = "key:UNICORN_KEY_X"` se resuelve al arrancar el servidor. Una referencia que no se resuelve deja el servidor desactivado con "falta la key UNICORN_KEY_X".
- Fuente `brave` (`web/brave.rs`, con el patrón `Spec`):
  - `GET https://api.search.brave.com/res/v1/web/search?q=…&count=…`, header `X-Subscription-Token`;
  - el resultado sale de `web.results[]` (`title`, `url`, `description`);
  - solo se registra si la key se resuelve; sin key, ni aparece ni se menciona;
  - "para qué sirve": "General web search via Brave Search API (needs your API key)";
  - un 401/403 desactiva con "key inválida";
  - verificá el endpoint y los campos contra la doc oficial al implementar; el fixture se escribe a mano.
- La key va solo en el header. La clave de caché y el hash de salud no la incluyen. Los errores se redactan.

## Tareas
- [ ] `keys.rs` (trait, `OsKeyStore`, `MemoryKeyStore` y `resolve`) y `[keys]` en `config.rs`.
- [ ] El soporte para headers por fuente en `Spec`/`SourceClient` (si no existe) y `web/brave.rs` con su fixture.
- [ ] Las refs `key:` en el env de MCP (`mcp/mod.rs`/`discover.rs`).
- [ ] Inyectar el `KeyStore` en la CLI (`catalog.rs`) y en los tests.
- [ ] Tests:
  - brave con la key en memoria → candidatos; sin key → no registrada;
  - 401 → desactivada;
  - la key no aparece en `sources.db` (caché, salud ni documentos) ni en la salida;
  - un MCP con `key:` recibe el valor;
  - una ref faltante → desactivado.

**Hecho (2026-11-29).** Executed: executor; corrections: 0.
- Evidencia: fmt, clippy y `cargo test --workspace`, con y sin `--no-default-features`, en verde (core 238/206, `web_sources` 14, CLI `mcp` 6, `mcp_source` 10). Tests de Brave con `MemoryKeyStore`:
  - la key va solo en el header y nunca en la URL, en `robots.txt`, en `sources.db` ni en los resultados;
  - 401/403 da "key inválida";
  - sin key, brave no se registra ni se menciona en `tools/list`.
- `key:ID` en el `env` MCP: el valor llega al hijo y no queda en disco; si falta la key, el servidor queda desactivado.
- Dependencias: `keyring` 4.2.0 (default: apple-native, windows-native y zbus-secret-service con crypto-rust; sin libdbus ni openssl) y `keyring-core` 1.x (`Entry::new_with_modifiers`).
- Formato de la credencial (compatible con `go-keyring Set("unicorn", id, key)`):

  | SO | Formato |
  |---|---|
  | Windows | target `unicorn:<id>`, user `<id>`, blob en UTF-8 (se lee con `get_secret`) |
  | macOS | servicio `unicorn`, cuenta `<id>`, prefijo `go-keyring-base64:` decodificado |
  | Linux | atributos `service=unicorn` y `username=<id>` |
- `resolve_key`: variable de entorno → almacén; un error equivale a "sin key". Con `UNICORN_HOME` (tests), `default_store()` es un almacén en memoria.
- Pendiente (prueba opcional del usuario): la interoperabilidad contra el almacén real (escribir con Go y leer con Rust) y los builds de Linux y macOS. El e2e por CLI contra el fixture no se hizo, porque la CLI no tiene override de URL base; está cubierto en core con `with_base`.

Docs: fuentes.md — las keys viven en el almacén seguro (servicio `unicorn`, cuenta = id, `UNICORN_KEY_BRAVE` por defecto, `[keys]` lo cambia) o en una variable de entorno con ese nombre, que gana; brave solo se registra con key; `key:ID` en el env de un MCP.

## Aceptación
- `UNICORN_KEY_BRAVE=test unicorn search x --web brave`, contra el fixture local, devuelve resultados, y `grep test sources.db` no encuentra nada.
- Sin key, `unicorn sources` y `tools/list` no mencionan a brave.
