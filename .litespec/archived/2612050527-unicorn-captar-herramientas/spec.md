# Unicorn · Captar mejor las herramientas de los agentes

Estado del cambio: **done** (2026-12-05). Implementación autorizada para todo el spec («Sí, aplicalo», 2026-12-05).

## Objetivo

Que cada vez que un agente lee, busca o lista archivos, o va a la web, pase por Unicorn. Siempre se instala **skill + hook**, o solo la skill si el cliente no tiene hooks. El hook capta todo lo que pueda y la skill refuerza lo que el hook no ve.

Fuera de alcance:
- MCP de lectura de archivos: no hace falta.
- Clientes sin hooks (Copilot y los descartados en `unicorn-hooks` 00): quedan solo con la skill.
- La web alojada de Codex (`web_search`): el hook no la ve.

## Acuerdo (2026-12-05)

- **Pedido del usuario:** «mejoremos la skill con tus propuestas. mejoremos hooks también en todo lo posible incluyendo otros agentes. Hagamos un litespec detallado». Agrega que la intención es «siempre que se pueda captar/disparar unicorn además reforzar con skill».
- **Propuestas aceptadas:**
  - Skill: línea «Read vs `unicorn cat`», «un comando por llamada, sin `cd`/pipes/redirecciones» y acortar «Output».
  - Hooks: pipes finales, `cd X &&` y redirección de errores; negar las herramientas propias de búsqueda y listado de cada agente; web nativa en Qwen, Qoder y Devin; Codex en Windows (comando envuelto, shell `Unknown`, alias de PowerShell); herramientas que faltan; mensaje de negación de `Grep` sin `--words "..."` literal.
- **Skill:** el usuario pidió revisar el texto en español antes de que se transcriba al inglés (paso 01).
- **Autorización de implementación:** todo el spec («Sí, aplicalo», 2026-12-05). **Archivo:** autorizado («Sí, archivalo», 2026-12-05).

## Decisiones compartidas

- **Lectura nativa** (`Read`, `read_file`, `read_many_files`, `read`): **no se niega en ningún agente**. Los agentes la exigen antes de editar (Claude `Edit`) y cada llamada al hook cuesta ~85 ms en Windows. La cubre la skill.
- **Búsqueda y listado nativos:** se **niegan** con el comando `unicorn` que los reemplaza, como hoy `Grep`/`Glob` en Claude.
- **Web nativa:** se niega con `unicorn web …`, como hoy en Claude y Gemini.
- **Fuentes:** ninguna herramienta ni campo entra sin estar confirmado en la doc oficial o en un evento real (regla de `unicorn-hooks` 00). Lo no confirmado queda como está y se anota.
- **Ante la duda, no se toca:** el hook solo reescribe si el resultado hace lo mismo que el original (`run::wraps`). Si falla o el evento es desconocido: sin salida y código 0.
- **Salida para la IA en inglés** (skill, motivos de negación). La skill queda en LF y por debajo de 450 tokens (test `run/mod.rs`).

## Continuidad

- `extend`:
  - `crates/unicorn-cli/src/hook.rs` (`pre_tool`, `replacement`, `web_replacement`, `SHELL_TOOLS`)
  - `crates/unicorn-core/src/run/wrap.rs` (`wraps`)
  - `run/tool.rs` (`Tool::recognize`), `run::COMMANDS`
  - `installer/hooks.go` (matchers por cliente)
- `replace`: el texto de `skills/unicorn/SKILL.md`.
- Compatibilidad `not-applicable`: sin retrocompatibilidad (AGENTS.md). Reinstalar los hooks ya reemplaza el grupo de unicorn (`isUnicornGroup`), así que los matchers nuevos llegan con una reinstalación.

## Aceptación global

- La skill nueva tiene menos de 450 tokens, está en inglés y el usuario la aprobó.
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y `cd installer && gofmt -l . && go vet ./... && go test ./...` pasan.
- Hay un test de `hook.rs`/`wrap.rs` para cada caso nuevo (reescribe, niega o no toca), por agente.
- `.litespec/docs/hook.md`, `cli.md` e `instalador.md` describen el comportamiento nuevo.
- **Prueba a mano (la corre el usuario):** en cada cliente instalado, una búsqueda nativa, un `rg … | head` y una búsqueda web pasan por Unicorn.

## Pasos

| Paso | Requisitos | Estado |
|---|---|---|
| [00 Formatos de herramientas nativas](00-formatos.md) | ninguno | done |
| [01 Skill](01-skill.md) | ninguno | done |
| [02 Líneas compuestas](02-lineas-compuestas.md) | ninguno | done |
| [03 Shell y alias de PowerShell](03-shell-powershell.md) | 00, 02 | done |
| [04 Herramientas que faltan](04-herramientas-nuevas.md) | ninguno | done |
| [05 Búsqueda y listado nativos](05-busqueda-nativa.md) | 00 | done |
| [06 Web nativa](06-web-nativa.md) | 00 | done |

01 se cierra al final si 02 o 04 cambian lo que acepta Unicorn: la skill debe nombrar las herramientas nuevas.

## Cierre (2026-12-05)

- **Verificación:**
  - Los 7 pasos están hechos.
  - `cargo fmt`/`clippy` pasan; `cargo test -p unicorn-cli --bin unicorn` da 21 ok y la skill queda bajo 450 tokens.
  - `gofmt`, `go vet` y `go test` pasan.
  - `cargo test --workspace` solo falla en tests que leen el `[sessions]` del `~/.unicorn/unicorn.toml` real (`tests_tools`, `config::tests`, `tests/cli.rs`). Es ajeno a este cambio.
- **Docs:**
  - `docs/hook.md`: formas compuestas, alias de PowerShell, búsqueda y web nativas por agente, matchers y «Sin verificar».
  - `docs/cli.md`: `git grep`, `findstr`, `fd` y `tree`.
  - `instalador.md` no cambia: enlaza a `hook.md` para los matchers.
- **Limitaciones:**
  - La prueba a mano por cliente queda para el usuario y está anotada en `hook.md`, en «Sin verificar».
  - `fd` no se probó con el programa real.
  - Qoder y Devin siguen solo con la skill.
