# 04 `unicorn hook`

**Estado:** done (2026-12-03).

**Resultado:** un subcomando que el agente ejecuta como hook. Antes de una herramienta de terminal devuelve el comando con `unicorn` delante; al iniciar la sesión devuelve la guía.

## Por qué un subcomando

El agente no ejecuta `unicorn rg …`: ejecuta un programa, le pasa un JSON por stdin (herramienta y comando) y espera un JSON por stdout (permitir, negar o reescribir). Lo que imprime el hook no le llega a la IA como resultado. Hace falta algo que lea ese JSON, decida con la lista blanca de unicorn y conteste en el formato del agente. En el binario es un solo lugar, con tests, sin depender de bash, PowerShell ni `jq`.

## Contrato

- **Uso:** `unicorn hook <evento> --agent <cliente>`, con `<evento>` = `pre-tool` o `session-start`. Se suma `hook` a `is_own`. Está oculto en `--help` (no es para personas).
- **`pre-tool`:**
  - Lee el JSON del agente. Toma el comando de la herramienta de terminal (Bash o PowerShell, según el paso 00).
  - **Se reescribe** solo si el comando es uno solo y empieza con una herramienta que unicorn reconoce (`Tool::recognize`) y que es de lectura: búsqueda, archivos, lectura y web.
  - **No se toca** si tiene `|`, `&&`, `||`, `;`, redirecciones o subshells, si ya empieza con `unicorn`, ni si es una escritura (`sed -i`, `find -delete`, `curl -d`): unicorn la ejecutaría tal cual y no gana nada.
  - **Reescritura:** `unicorn ` + el comando original, sin volver a partirlo ni a citarlo.
  - **Claude Code, herramientas propias** (`Grep`, `Glob`): se niegan con un motivo corto que dice qué correr en su lugar (`unicorn rg …`, `unicorn find …`). `Read` no se toca: Claude lo necesita para editar.
- **`session-start`:** devuelve como contexto el cuerpo de la skill (`run::guide()`), en el campo del agente (paso 00).
- **Formatos de salida:** una variante por familia (Claude, Gemini, Copilot), elegida con `--agent`. Agregar un cliente es sumar un nombre a una familia o una variante nueva.
- **Ante cualquier error** (JSON inválido, campo que falta, agente desconocido): no se imprime nada y se sale con código 0, así el agente ejecuta el comando original. Nunca se bloquea una herramienta por un fallo del hook.
- **Rápido:** no se carga el índice, ni los modelos, ni `unicorn.toml`. No se anota en `stats.json`.

## Tareas

- [x] `crates/unicorn-cli/src/hook.rs`: lectura de stdin, decisión y salida por familia.
- [x] Reutilizar la lista blanca y la clasificación de lectura o escritura del núcleo (no duplicarla).
- [x] Tests con los JSON de ejemplo de cada agente (paso 00): reescribe, no toca (pipe, `&&`, escritura, ya tiene `unicorn`, herramienta desconocida), niega `Grep` y `Glob`, inicio de sesión, entrada inválida → salida vacía y código 0.

## Aceptación

- Tests en verde con y sin `--no-default-features`.
- `echo '{…rg foo…}' | unicorn hook pre-tool --agent claude` devuelve `unicorn rg foo`.

## Hecho

- `crates/unicorn-core/src/run/wrap.rs`: `Shell { Posix, PowerShell, Unknown }` y `wraps(línea, shell)`. Reutiliza `split_command`, `Tool::recognize`, `tool::reserved`, `Tool::scan`, `tool::is_direct` y `web::parse_fetch` (no duplica la lista blanca). Nombres por shell: `ls`, `cat`, `find`, `curl`, `wget` solo en bash (en PowerShell son alias o el `find` de Windows); `dir`, `type`, `gc` solo en PowerShell (en bash, `type` es otra cosa).
- `crates/unicorn-cli/src/hook.rs`: `main.rs` lo atiende antes de clap (un error de uso de clap saldría con 2, que bloquea la herramienta). Formatos: Claude, Qwen, Qoder y Devin con `updatedInput` **sin** `permissionDecision` (Claude: "Deny and ask rules are still evaluated"; así unicorn no aprueba nada por la persona); Codex con `allow` (lo exige para `updatedInput`); Gemini con `tool_input` y `BeforeTool`. La shell: `PowerShell` si la herramienta se llama así; `Bash` de Claude es bash; el resto, bash en Unix y desconocida en Windows.
- El comando reescrito usa `unicorn` si está en el PATH; si no, la ruta del binario sin espacios.
- Tests: 4 en `wrap.rs`, 7 en `hook.rs` y `the_hook_rewrites_reads_and_never_fails` en `tests/cli.rs` (código 0 siempre).
- Probado a mano con el binario: `rg -n opacity src` → `unicorn rg -n opacity src`; una línea de PowerShell con `|` no se toca; `Grep` se niega con `unicorn rg -n 'fn main' crates --words "..."`; `session-start` devuelve la guía.
