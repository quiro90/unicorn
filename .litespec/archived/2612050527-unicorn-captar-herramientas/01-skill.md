# 01 Skill

**Resultado:** `skills/unicorn/SKILL.md` más clara sobre cuándo usar Unicorn y cuándo la lectura nativa, sin perder nada de lo que dice hoy y por debajo de 450 tokens. Es lo único que tienen los clientes sin hook (Copilot), y en los demás refuerza al hook.

## Cambios acordados

1. **Lectura nativa:** `Read` (o la lectura propia del agente) solo para archivos que se van a editar. Para explorar: `unicorn cat FILE --words "…"`, `FILE:A-B` o `FILE#name`.
2. **Forma del comando:** un comando por llamada, sin `cd X &&`, pipes ni redirecciones. Reemplaza «No pipes or redirections». Unicorn ya limita la salida, así que `| head` no hace falta.
3. **Output:** acortar la línea a la mitad, sin perder el orden (alta relevancia, baja relevancia, omitido).
4. **Lista de herramientas:** agregar las que sume 04 (`fd`, `tree`, `git grep`, `findstr`, si entran).
5. **Descripción** (frontmatter): sumar la búsqueda y el listado nativos («Grep/Glob tools») y la lectura para explorar. Sigue siendo una sola frase.

Se mantienen sin cambios: `--words`, `--weight`, STOP, `recall`, web y `FILE:A-B`/`FILE#name`.

## Tareas

- [x] Redactar el texto nuevo **en español** y mostrárselo al usuario; esperar su visto bueno.
- [x] Transcribirlo al inglés en `skills/unicorn/SKILL.md` (LF).
- [x] Revisar que `run::guide()` (`crates/unicorn-core/src/run/mod.rs`) siga tomando el cuerpo bien.
- [x] `cargo test --workspace`: el test de tokens (`run/mod.rs`, `< 450`) pasa.
- [x] Docs: `.litespec/docs/hook.md` si cambia lo que dice el inicio de sesión (solo si hace falta).

## Aceptación

- El usuario aprobó el texto en español y la versión en inglés dice lo mismo.
- Menos de 450 tokens (test), sin CRLF.
- Ninguna regla de la versión actual se perdió (comparar línea por línea).

## Hecho

- El usuario aprobó el texto en español («Sí, escribila», 2026-12-05). `skills/unicorn/SKILL.md` quedó en inglés, en LF:
  - Cuerpo nuevo, con la lista de herramientas de 04.
  - En `description` se agregaron «the Grep/Glob tools» y «to explore files instead of Read».
- Para entrar en el tope se acortaron frases sin quitar ninguna regla: «best pages summarized», «with what you have» y la explicación de `--weight`.
- `run::guide()` sigue tomando el cuerpo sin el frontmatter.
- **Checks (2026-12-05):**
  - `every_command_in_the_skill_is_whitelisted` (tokens < 450) pasa.
  - `cargo fmt`/`clippy` pasan.
  - `cargo test --workspace --no-fail-fast` solo falla por el `[sessions]` del `~/.unicorn/unicorn.toml` real, que es ajeno a este cambio (`tests_tools`, `config::tests` y los tests de `cli.rs`).

Docs: ninguna; `hook.md` ya dice que el inicio de sesión entrega la skill.
