# 06 Rust: el aviso de la caché web pasa a `dev_log!`

Estado: done · Requiere: —

## Resultado

`unicorn-core` deja de escribir por su cuenta en stderr. Cuando la caché de fuentes no se puede abrir y Unicorn usa una en memoria, se registra un evento de diagnóstico en las compilaciones `--debug`. En release no se ve nada. La respuesta web es la misma en los dos casos.

## Decisión del usuario (2026-12-09)

«Pasarlo a dev_log». Era la opción 1 de las tres planteadas; las otras eran una nota en la salida web o aclarar AGENTS.md.

**Motivo:** el respaldo en memoria responde igual, así que a la IA no le sirve el aviso. La causa (carpeta de solo lectura, sandbox) se busca con el registro de diagnóstico.

## Hallazgos (árbol del 2026-12-09)

- **`crates/unicorn-core/src/sources/store.rs:117`, `Store::open_default`:** si `~/.unicorn/tmp/sources.db` no se puede abrir o escribir, usa `Self::open(":memory:")` y antes hace `eprintln!("unicorn: source cache kept in memory ({path}: {e})")`.
- **Es el único `eprintln!` o `println!` de producción en `unicorn-core`.**
- **Único llamador:** `run/web/online.rs:105`. El aviso le llega a la IA con cada `unicorn web` o `curl` en un equipo así.
- **AGENTS.md, «Verificar»:** el código registra con `unicorn_core::dev_log!`, que es el único punto, y ningún módulo escribe logs propios.
- **`dev_log!`** (`devlog/mod.rs:26-44`) recibe área y evento como identificadores libres; no hay un registro de áreas en el código. El área `net` ya existe (`sources/net.rs:349` y `470`) y figura en la lista de áreas de `benchmarks.md:26`.

## Decisiones

- **Reemplazo:** `crate::dev_log!(net, cache_in_memory { path: path.display().to_string(), error: format!("{e:#}") })`. Se usa el área `net` porque la caché de fuentes es parte del acceso a la red; no se crea un área nueva. El nombre del evento puede ajustarse al de los demás eventos de `net` si siguen otra forma.
- **Sin la feature `dev-log`** no queda nada: ni texto en el binario ni salida.
- **No cambia el comportamiento del respaldo:** sigue cayendo a la caché en memoria.

## Tareas

- [x] `sources/store.rs::open_default`: `dev_log!` en lugar de `eprintln!`. Actualizar el comentario de la función si menciona el aviso.
- [x] Docs `benchmarks.md:26`: en la lista de áreas, `net` suma el evento `cache_in_memory`, si la lista detalla eventos por área. Si no los detalla, no hace falta tocarla.

## Aceptación

- Requeridos: `cargo test -p unicorn-core sources::` y `cargo clippy -p unicorn-core --all-targets -- -D warnings`. Con la feature: `cargo clippy -p unicorn-core --all-targets --features dev-log -- -D warnings` (lo corre `./unicorn_build.ps1 --test`).
- Grep de cierre: `grep -rn "eprintln!\|println!" crates/unicorn-core/src` sin resultados fuera de los tests.
- Test opcional: hoy no hay un test de `open_default` con una carpeta no escribible. No se agrega, porque el comportamiento visible (la caché en memoria) no cambia y la línea de diagnóstico solo existe con la feature.

## Resultado de checks

- Hecho el 2026-12-09:
  - `cargo test -p unicorn-core sources::`: 73 ok.
  - `cargo clippy -p unicorn-core --all-targets -- -D warnings`: ok, con y sin `--features dev-log`.
- **Grep:** no queda ningún `eprintln!` ni `println!` en el código de producción de `unicorn-core`.
- `benchmarks.md:26` no se tocó: lista las áreas sin detallar los eventos de `net`.

Docs: none. El área `net` ya está documentada y el evento solo existe en compilaciones de diagnóstico.
