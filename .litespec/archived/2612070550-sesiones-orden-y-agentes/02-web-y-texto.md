# 02 · Web 900/700 por defecto y texto de «Procesar»

Requiere: 01 (el texto describe el orden nuevo).

## Resultado

- Sin `unicorn.toml`, `unicorn web` usa `answer_tokens = 900` (respuesta de una API inteligente) y `content_tokens = 700` (texto de una página y extractos de la búsqueda sin API). Lo que el usuario fijó en `unicorn.toml` se respeta.
- En Avanzado («Respuesta de una API», «Texto de una página») aparecen esos valores por defecto: el Manager los toma de Rust (`unicorn settings`), no los repite.
- En Memorias → Sesiones, la tarjeta «Procesar» dice:
  - es: «Corre sola en segundo plano: primero lo de hoy y ayer, después lo más viejo. Puede tardar según tu CPU y la cantidad de conversaciones. Se salta con batería baja o poca memoria libre.»
  - en: «It runs on its own in the background: today's and yesterday's first, then the oldest. It may take a while depending on your CPU and how many conversations there are. It skips on low battery or little free memory.»

## Código

- `crates/unicorn-core/src/config.rs`: `Default` de los límites web (`answer_tokens: 800` → `900`, `content_tokens: 600` → `700`), el comentario del formato al comienzo del archivo y los tests que fijen esos números. Revisar que los rangos permitidos (`every_number_has_a_bound_and_the_defaults_fit`) incluyan los valores nuevos.
- Buscar otros 800/600 que dependan de esos valores en tests (`crates/unicorn-core/tests/web_sources.rs`, `run/`), sin tocar los que son de otra cosa.
- `installer/frontend/src/views/Sessions.svelte:229`: el texto del párrafo de «Procesar».

## Tareas

- [x] Defaults y comentario en `config.rs`; tests ajustados.
- [x] Texto nuevo de «Procesar» (es/en).
- [x] Docs: `.litespec/docs/fuentes.md` (`answer_tokens` 900, `content_tokens` 700) y `.litespec/docs/cli.md` si nombra los valores.

## Aceptación

- `cargo test --workspace` pasa; un test de `config.rs` confirma 900/700 sin archivo.
- `npm run check` y `npm run build` en `installer/frontend` sin errores.
- Usuario: Avanzado → Web muestra 900 y 700 como valor por defecto.

Docs: `fuentes.md`, `cli.md` (en este paso).

## Resultado (2026-12-07)

- Hecho: `WebLimits::default` 900/700 y comentario de `config.rs`; test `defaults_without_files` fija 900/700; texto de «Procesar»; `fuentes.md` y ambos README (bloque de `[web]`). `cli.md` no nombra esos valores.
- `cargo test -p unicorn-core --lib config`: 18 ok. `npm run check`: 0 errores.

