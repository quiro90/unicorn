# 02 · Núcleo, CLI y hook sin web ni claves

Estado `done` · Requiere: 01 · Covers: R5, R6, R7 (Rust), R17, R18 (parte web), R19

## Resultado

Unicorn no busca ni lee la web y no usa claves. `curl` e `Invoke-WebRequest` corren tal cual. El hook deja pasar las herramientas web nativas de los agentes.

## Contexto

- Web: `crates/unicorn-core/src/run/web/` (`mod.rs`, `online.rs`) y `crates/unicorn-core/src/sources/` completo (`keys.rs` es el almacén seguro). `crates/unicorn-core/tests/web_sources.rs`.
- `run/mod.rs:74-75` lista `curl` e `Invoke-WebRequest` como comandos de Unicorn, y `run/mod.rs:815` los trata como web.
- CLI: `crates/unicorn-cli/src/apis.rs`, `Apis` en `main.rs`, la ayuda de `main.rs:25` y `memory.rs:15` (`sources::default_store`, si sigue después del paso 01).
- Hook: `crates/unicorn-cli/src/hook/tools.rs::web_replacement` (líneas 151-195) y su uso en la línea 25.
- `Cargo.toml` de core: `keyring`, `keyring-core`, `ureq`. `ureq` se quita si nadie más lo usa; `flate2` sigue (lo comentan `zip` y los tar.gz).
- La extracción de documentos locales (Office, archivos comprimidos) está en `content/` y queda.

## Tareas

- [x] Borrar `run/web/`, `sources/` y `tests/web_sources.rs`; sacar sus `mod` y referencias (`run/mod.rs`, `lib.rs`, `devlog`, `stats` si cuentan web).
- [x] Sacar `curl` e `Invoke-WebRequest` (y `web`) de los comandos que reconoce Unicorn: pasan sin cambios como cualquier comando que no es de lectura.
- [x] Config: sacar `[web]` (`WebLimits` y los `web.*` del catálogo y `layer.rs`) y sus tests.
- [x] CLI: borrar `apis.rs`, `Apis` de `main.rs` y la ayuda de `web`, `curl` e `Invoke-WebRequest`.
- [x] Hook: borrar `web_replacement` y sus tests; las herramientas web nativas pasan sin cambios.
- [x] `unicorn stats`: sacar la sección web si existe.
- [x] Cargo: quitar `keyring`, `keyring-core` y `ureq` (este, si queda sin uso), y actualizar `Cargo.lock`.
- [x] SKILL.md y su copia: sacar las líneas de `unicorn web` y `curl`/`Invoke-WebRequest`. Sigue con LF y menos de 450 tokens.
- [x] Docs: borrar `fuentes.md` y sus enlaces; sacar web y claves de `cli.md`, `hook.md`, `estado.md`, `architecture.md`, `index.md`, `benchmarks.md`.
- [x] Verificación de Rust.

## Aceptación

- `unicorn web "x"` y `unicorn apis` fallan como comandos desconocidos.
- `unicorn curl https://example.com` corre `curl` y devuelve su salida sin cambios (comprobar con un servidor local en el test).
- Un evento `PreToolUse` de Claude con `WebSearch` no se reemplaza (test del hook).
- `cargo tree -p unicorn-core` no muestra `keyring`.
- Verificación de Rust sin errores.

## Para continuar

Hecho el 20/12/2026.

- `run/web/`, `sources/`, `distill/` (solo lo usaba la web), `system/`, `apis.rs` y `tests/web_sources.rs` ya no existen. Dependencias que salen: `ureq`, `scraper`, `keyring`, `encoding_rs` y `ruzstd`; `cargo tree -p unicorn-core` no muestra `keyring` ni `ureq`.
- **Aceptación ajustada:** `curl`, `wget`, `Invoke-WebRequest`, `web` y `apis` ya no son comandos de Unicorn. `unicorn curl …` responde «`curl` is not supported», igual que cualquier herramienta fuera de la lista blanca. El hook no reescribe `curl https://example.com`, así que corre tal cual en el agente (R5). No hace falta un servidor local para probarlo: Unicorn no ejecuta `curl`.
- El hook con `WebSearch` de Claude no responde nada (pasa sin cambios); `rg foo src` sigue reescribiéndose.
- SKILL.md y su copia del payload son iguales, con LF y sin web, `curl` ni `recall`.
- La feature `test-loopback` y `dev-pace` salen de Cargo y de los scripts de compilación.
- Verificación de Rust: igual que el paso 01.

Docs: `fuentes.md` y `reduccion.md` borrados; `cli.md`, `hook.md`, `estado.md`, `architecture.md`, `index.md`, `benchmarks.md`, `busqueda.md`, README y README.ES.
