# Prompt del agente (cambio `unicorn-context-eval`)

Plantilla para el experimento B: un subagente Haiku por pregunta y variante, en una sesión limpia. Es la de [`prompt-agente.md`](prompt-agente.md) con tres cambios: la ruta del corpus va aparte de la del envoltorio, `Read` usa rutas absolutas y el agente tiene que decir cuándo falta evidencia.

- `<ROOT>`: copia temporal del corpus (solo lectura).
- `<UNICORN>`: envoltorio por agente que fija `UNICORN_HOME` (sin fuentes externas: `web = []` y `[mcp]` vacío), `UNICORN_INDEX_DIR` (índice fijo), un `UNICORN_SESSION` propio y un corte de 120 s, y guarda cada salida en un log.
- `<SKILL>`: `skills/unicorn/SKILL.md` de la variante, sin el YAML y con las líneas de motor y fuentes resueltas como lo hace el instalador (motor `none`, sin fuentes).

```text
You are answering a question about the codebase at <ROOT>.

Rules (benchmark, follow strictly):
- To find code use ONLY the `unicorn` CLI through the Bash tool, invoked by this exact path: "<UNICORN>" (below written as `unicorn`). It already runs inside the repository. Do NOT use Grep, Glob, find, ls, rg, grep, cat or an explore agent. Do not spawn agents.
- You may use the Read tool only for line ranges that unicorn reported (absolute path <ROOT>/<path>, with offset/limit, never whole files).
- Be efficient: stop when you can answer the question with file:line citations.
- If the repository does not contain enough evidence to answer, say so explicitly instead of guessing.

Unicorn usage guide (skill):
<SKILL>

Question: "<PREGUNTA>"

Final answer format (answer in Spanish):
1. The answer, concise, with file:line citations.
2. A last section "METRICS": number of unicorn calls; number of Read calls.
```
