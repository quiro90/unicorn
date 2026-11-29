# 10 · Seguridad de red, MCP de solo lectura y `${VAR}`

Execution: medium | review: ninguna petición sale a una IP privada, ni siquiera tras un redirect

**Prerrequisitos:** 04 (`sources/mcp/{discover,mapping}.rs`) y 05 (`read`, `WebReader`, `net.rs`).

**Resultado:** la red y los MCP externos no se pueden usar para llegar a la red interna ni para modificar nada, y los servidores configurados con `${VAR}` arrancan con el valor real.

## Decisiones
- `net.rs`: antes de cada petición y en **cada salto de redirect** (los redirects pasan a manejarse a mano, con un máximo de 5), se resuelve el host y se rechazan loopback, privadas (RFC 1918, ULA `fc00::/7`), link-local (`169.254/16`, `fe80::/10`), CGNAT `100.64/10`, `0.0.0.0` y multicast. El error es `NetError::Blocked` con el motivo "dirección interna".
  - Para los tests hay una excepción inyectable en `Policy`/`Client` (por ejemplo `allow_loopback`), nunca por variable de entorno ni flag de la CLI.
- Solo `http`/`https`. Una URL con `user:pass@` se rechaza.
- Solo texto: con `Content-Type` `text/*`, `application/json`, `application/xml`, `application/*+json|+xml` o ausente; el resto se rechaza con "contenido no textual". `Page` suma el content-type, y `read` lo usa para decidir si es HTML en lugar de mirar el inicio del cuerpo.
- MCP de solo lectura (`mapping.rs`):
  - una herramienta cuyo nombre (en tokens separados por `_`, `-` o camelCase) contiene `create`, `update`, `delete`, `remove`, `send`, `post`, `write`, `edit`, `set`, `add`, `move`, `merge`, `close`, `assign`, `comment`, `upload`, `publish`, `execute` o `run` nunca se elige para buscar ni para leer;
  - lo mismo para una fijada en `sources.toml`: en ese caso, error de config claro;
  - si el servidor expone `annotations.readOnlyHint = false` o `destructiveHint = true`, también se excluye.
- Expansión en las definiciones descubiertas (`discover.rs`), sobre `command`, `args` y `env`:
  - `${VAR}`, `${VAR:-default}` y `${env:VAR}` se expanden;
  - una variable sin valor ni default queda vacía y suma el aviso `variable VAR sin definir`, sin romper;
  - `${input:…}` o cualquier otra forma `${x:…}` desconocida desactiva el servidor con "requiere input interactivo";
  - el hash de salud se sigue calculando sobre la definición **sin expandir** (los nombres), así los valores nunca entran al hash.

## Tareas
- [ ] Filtro de direcciones internas, redirects manuales y validación de esquema y credenciales en `net.rs`; content-type en `Page`.
- [ ] La excepción de loopback solo en tests, con los tests de `net_tests.rs`, `web_sources.rs` y `read.rs` adaptados.
- [ ] El filtro de herramientas de escritura en `mapping.rs`, más la validación del mapeo de `sources.toml`.
- [ ] La expansión `${…}` en `discover.rs`.
- [ ] Tests:
  - redirect de 127.0.0.1 (permitido en el test) a `10.0.0.1` → bloqueado sin conectar;
  - `http://user:pw@host` → rechazado;
  - `image/png` → rechazado;
  - un fake-mcp con `delete_item` y `search_items` elige `search_items`, y con solo `delete_search` no hay búsqueda;
  - `${FOO}`, `${FOO:-x}`, `${env:FOO}` y `${input:tok}`.

**Hecho (2026-11-29).** Executed: executor; corrections: 1 (versión de esquema de `sources.db` y `robots.txt` en cada salto).
- Evidencia: fmt, clippy y `cargo test --workspace`, con y sin `--no-default-features`, en verde (core 231/199, `mcp_source` 18, `web_sources` 47, CLI `read` 10). Tests:
  - redirect a `10.0.0.1` bloqueado sin conectar;
  - cliente estricto contra `127.0.0.1`, `localhost`, `169.254.169.254` y `[::1]`;
  - credenciales en la URL y `image/png` rechazados;
  - con `delete_item` y `search_items` se elige `search_items`;
  - `${FAKE_SECRET}` expandido sin dejar rastro en disco;
  - `${input:…}` desactiva;
  - un `sources.db` viejo se recrea.
- Review: `sources/guard.rs` (`GuardedResolver` sobre el `Resolver` de ureq) verifica la IP que de verdad se usa, en cada salto, con proxy desactivado. La excepción de loopback está en `Client::with_loopback(..)` y en la feature `test-loopback`, que solo activa la dev-dependency de unicorn-cli; no entra en `cargo build`/release.
- `mcp/expand.rs` (nuevo) expande `${…}`. `mapping.rs` excluye 19 verbos de escritura y `readOnlyHint=false`/`destructiveHint=true`. `Page.content_type` decide si el contenido es HTML. `SCHEMA_VERSION` 2 en `PRAGMA user_version`.

Docs: fuentes.md — `read` y las fuentes bloquean direcciones internas (también tras redirects y sin rebinding) y aceptan solo texto por http(s); los MCP son de solo lectura; `${VAR}`/`${VAR:-x}`/`${env:VAR}` se expanden y `${input:…}` desactiva.

## Aceptación
- `read http://10.0.0.1/` y `read http://localhost/` (sin la excepción de test) dan "dirección interna" sin abrir conexión.
- El servidor falso definido con `env: {"T": "${FAKE_SECRET}"}` recibe el valor real, y el valor no aparece en `sources.db`.
- `cargo test --workspace` y clippy en verde, con y sin `--no-default-features`.
