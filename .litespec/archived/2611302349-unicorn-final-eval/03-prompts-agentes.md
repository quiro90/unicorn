# 03 Prompts, variantes y agentes

**Resultado:** el mismo prompt por pregunta y variante, para cualquier agente, y `bench/agents.json` dice cómo correr cada uno.

## Contrato

- `bench/prompts/template.md`, con estas partes:
  - **Consigna común:** responder en español con citas `archivo:línea`; ser eficiente; decir "no hay evidencia" si no la hay; no usar subagentes. El formato de la respuesta es fijo: respuesta y citas.
  - **Bloque por variante:**
    - `native`: "usá tus herramientas habituales"; Unicorn no está disponible: no está en el PATH del proceso ni en la configuración MCP.
    - `mixed`: "tenés además Unicorn", con la skill de `skills/unicorn/SKILL.md` renderizada, o Unicorn configurado como MCP. El agente elige qué usar.
    - `unicorn`: "para buscar y leer usá solo Unicorn; no uses grep, glob, find ni leas archivos enteros".
  - `{question}` y `{corpus}`: el corpus es `bench/llama.cpp`, el directorio de trabajo del agente.
- `bench/prompts/` guarda también los prompts ya armados por pregunta y variante, para el modo manual.
- `bench/agents.json`: una entrada por agente.
  - Campos: `{name, check: "comando --version", run: ["...", "{prompt_file}"...], unicorn: "mcp"|"skill", mcp_config: …, metrics: "claude-json"|"codex-json"|"opencode-json"|"none", model_flag}`.
  - Entradas: Claude Code (`claude -p --output-format json`), Codex (`codex exec --json`), opencode (`opencode run`, modelo por flag) y MiniMax Code (comando a verificar).
  - Un adaptador `generic` sin métricas.
- Unicorn se da por un **wrapper**, `bench/bin/unicorn` y `unicorn.cmd`, que registra cada llamada (argumentos, tiempo y largo de la salida) en `bench/work/<corrida>/unicorn.log` y llama al `unicorn` real (PATH o `UNICORN_BIN`). Así se cuentan las llamadas en cualquier agente.

## Tareas

- [x] Plantilla y bloques de variante. Probar a mano que cada variante se entiende.
- [x] Verificar en esta máquina el modo sin intervención y las métricas de cada CLI: `claude`, `codex`, `opencode` y MiniMax Code (hoy fuera del PATH de Git Bash). Anotar cómo se limita cada uno a sus herramientas nativas y cómo se le pasa el MCP.
- [x] Wrapper multiplataforma (`sh` + `cmd`, o un `.py` con lanzadores).

## Aceptación

- Para cada agente disponible: `check` responde y una pregunta trivial corre sin intervención en las 3 variantes.
- En `native`, el log de Unicorn queda vacío. En `unicorn`, el agente no llama a grep ni lee archivos enteros; se revisa en el transcript.

## Hecho (2026-11-30)

- `bench/prompts/template.md` más `variants/{native,mixed,unicorn}.md`.
  - La skill se renderiza desde `skills/unicorn/SKILL.md` como el instalador: motor `none`, sin línea MCP y sin fuentes web.
  - `run.py --write-prompts` deja 51 prompts en `bench/prompts/<variante>/<id>.md`.
- `bench/bin/unicorn` (sh, LF por `.gitattributes`), `unicorn.cmd` y `unicorn_wrap.py`:
  - registran args, segundos, rc y caracteres de salida en `UNICORN_BENCH_LOG`;
  - llaman a `UNICORN_BIN`.
  - En `native`, el runner saca del PATH toda carpeta con `unicorn`.
- `bench/agents.json`: claude, codex, opencode, minimax (manual) y generic.
  - Unicorn va como `skill` en todos, por CLI con el wrapper. Así cada llamada queda en el log; con MCP se vería una sola.
  - Claude limita las herramientas por variante con `--tools`, `--allowedTools` y `dontAsk`. Además usa `--strict-mcp-config` y `--disable-slash-commands`.

**Verificación de CLIs (esta máquina):**

| Agente | Resultado |
|---|---|
| `claude` 2.1.332 | Corrida de humo en las 3 variantes (paso 04). En `unicorn` solo usó `Bash(unicorn ...)`. En `native`, 0 llamadas a Unicorn. |
| `opencode` 2.4.3 | Fuera del PATH: el CLI está en `resources/opencode-cli.exe` de la app de escritorio y se pasa con `--bin`. Una pregunta trivial con `opencode/big-pickle` corrió en las 3 variantes: `native` usó `glob` (0 llamadas a Unicorn), `mixed` usó `unicorn files` más `glob` y `unicorn` usó solo `unicorn files`. Métricas `opencode-json` completas. |
| `codex` 0.172.0 | `--version` responde y se verificó el formato `--json` (`turn.completed.usage`, items `command_execution` y `mcp_tool_call`). Con `-s read-only` el sandbox de Windows falla (`CreateProcessWithLogonW 1058`): el agente no puede correr comandos. La corrida sin sandbox fue rechazada por el clasificador de permisos de la sesión y no se forzó. |
| MiniMax Code | App Electron. `~/.minimax/bin` solo trae `mcode-tools` (conectores), sin modo sin intervención. Queda en modo manual. |

**Excepción a la aceptación:** Codex no corrió sin intervención en las 3 variantes. Antes de medir Codex, el usuario decide el modo de sandbox en esta máquina y lo anota.

Docs: benchmarks.md — Unicorn se da por CLI con un wrapper que registra cada llamada; opencode está verificado; Codex depende del sandbox en Windows; MiniMax Code va en modo manual.
