# 05 · Hook y skill: `unzip`, `tar` y `7z` de solo lectura

## Resultado

Cuando el agente usa por costumbre las herramientas de comprimidos para mirar, el hook las pasa por unicorn. Cuando extraen, corren tal cual.

| Comando | Equivale a |
|---|---|
| `unzip -l X.zip`, `unzip -Z1 X.zip`, `zipinfo X.zip` | `unicorn ls X.zip` (recursivo) |
| `unzip -p X.zip a/b`, `unzip -c X.zip a/b` | `unicorn cat X.zip/a/b` |
| `tar -tf X`, `tar -tzf X` (y variantes con `v`) | listado de `X` |
| `tar -xOf X a/b` (y `-xzOf`) | `unicorn cat X/a/b` |
| `7z l X.7z` | listado de `X` |
| cualquier otra forma (`unzip X`, `tar -xf`, `7z x`, `Expand-Archive`) | corre tal cual (`tool::is_direct`) |

La skill suma una línea, del estilo *"Archives and Office docs read like folders and text: `unicorn cat x.zip/a.rs`, `unicorn rg PAT x.docx` (no unzip, no python)."*, sin pasar de 450 tokens.

## Prerrequisito

Del paso 03: `content::path::resolve` acepta rutas virtuales y los listados de un comprimido funcionan en el motor interno. El paso 02 no hace falta, pero si está hecho la línea de la skill nombra documentos.

## Decisiones locales

- Variantes nuevas en `run/tool.rs:21 Tool`: `Unzip`, `Tar` y `SevenZip`, reconocidas en `recognize` (:46), con `name`, `family` (Files o Read según la forma), `style` y `takes_value`.
  - `is_direct` (:215) es verdadero salvo en las formas de la tabla, igual que `Sed` con `sed_prints_only` (:254). Así `tar -x` nunca se envuelve.
- Cada forma se traduce a una lectura o un listado internos antes de `real::run`. No hay ejecución real de `unzip` ni de `tar` para estas formas, ni un respaldo nuevo: reusan `builtin::files`/`builtin::read` sobre la ruta virtual.
  - Hay que agregar los casos en `builtin::read_slices` (`read.rs:47`, hoy `unreachable!`), en `shortcut` y en `read_targets`.
- `run/wrap.rs`: los tres nombres van en `ANY` (:19), porque son iguales en todas las shells. `run/mod.rs:55 COMMANDS` y `SKILL.md` se actualizan juntos; los obliga el test `every_command_in_the_skill_is_whitelisted` (`run/mod.rs:698`).
  - **Supuesto:** si la línea no entra en los 450 tokens, se nombran solo `unzip -l` y `tar -tf`, y el resto queda en `cli.md`.

## Tareas

- [x] Traducción de las formas de solo lectura a un listado o una lectura internos (en lugar de variantes de `Tool`; ver el resultado).
- [x] `wrap.rs` y `skills/unicorn/SKILL.md` (LF, menos de 450 tokens). `COMMANDS` no cambia: `unzip` y `tar` no son herramientas propias.
- [x] Tests:
  - `run::rewrite` envuelve `unzip -l x.zip` y `tar -tzf x.tgz`, y no toca `unzip x.zip`, `tar -xzf x.tgz`, `7z x x.7z` ni `Expand-Archive`;
  - las salidas coinciden con `unicorn ls`/`cat` sobre la ruta virtual;
  - el test de tokens de la skill pasa.
- [x] Docs: `hook.md` (formas reescritas y las que corren tal cual), `cli.md` (las herramientas nuevas en la superficie). Al cerrar, una línea en `README.md` y `README.ES.md`.

## Aceptación y verificación

- Tests de arriba con la verificación de Rust de AGENTS.md.
- Manual, a cargo del usuario: en una sesión de Claude Code con el hook instalado, pedir «qué hay en backup.zip» y ver que el primer comando ya devuelve el listado vía unicorn.

## Resultado de la aplicación (2026-12-06)

- **Desvío, más simple:** en lugar de las variantes `Tool::Unzip`, `Tar` y `SevenZip`, hay una traducción, `run/archives.rs::translate` (nuevo):
  - las formas de listar pasan a `find X` y las de imprimir a `cat X/m…`;
  - se aplica en `execute_in_measured` antes de reconocer la herramienta, y en `wrap::wraps`, que envuelve lo que se traduce;
  - lo demás no se reconoce y el hook no lo toca.
  - Así no cambian `real.rs`, las familias ni el respaldo, y no hay código nuevo de listado o lectura.
- **Formas cubiertas:**
  - listar: `unzip -l/-v/-Z/-Z1/-1` (más `-q/-qq`), `zipinfo [-1/-l/-s/-m] X`, `tar` con `t` y `f` (agrupado, sin guion, separado o `--list --file`; `z` y `v` permitidos), `7z l X`;
  - imprimir: `unzip -p/-c X m…`, `tar` con `x`, `O` y `f`.
  - Cualquier otro flag (bzip2, xz, `-d`, `-o`) no se traduce.
- **Skill:** la guía estaba en 449 de 450 tokens. Quedó en 449:
  - se suma `x.zip/a.rs = in an archive` a la línea de `FILE:A-B`;
  - se sacaron dos aclaraciones de poco valor, «(output is capped)» y «Optional.»;
  - los documentos y comprimidos van en la `description` del frontmatter, que no cuenta para el tope y es lo que ve el agente en la lista de skills.
- **Docs:** `hook.md`, `cli.md`, `README.md`/`README.ES.md` (una viñeta, y en Descargas se dice que los documentos por URL se leen) y `AGENTS.md` (mapa: `content/`).
- **Checks:**
  - `cargo test -p unicorn-core`: 432 ok. Tests nuevos: `run::archives::tests` (2), `wrap::tests::archive_tools_are_wrapped_only_to_look` y los casos `unzip -l`/`tar -xzOf` en `archives_are_listed_searched_and_read_like_folders`;
  - `every_command_in_the_skill_is_whitelisted` ok;
  - `go test -run TestRepoSkill` ok.
- **Pendiente para el usuario:** en una sesión de Claude Code con el hook instalado (hace falta reinstalar con el binario nuevo), pedir «qué hay en backup.zip».

Docs: hook (formas de comprimidos que se envuelven y las que no), cli (traducción en `run/archives.rs`).
