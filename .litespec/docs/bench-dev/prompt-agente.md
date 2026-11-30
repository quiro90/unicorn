# Prompt de los agentes (variante B, Unicorn)

Plantilla usada en la corrida del 2026-11-28 con Claude Code. Reemplazar `<REPO>`, `<UNICORN>` y `<PREGUNTA>`. Para otra herramienta (Codex, GitHub Copilot, opencode), usar el mismo texto y cambiar solo el nombre de las herramientas permitidas.

- `<UNICORN>` es un envoltorio por tarea y por motor que fija `UNICORN_INDEX_DIR` (índice ya construido), un `UNICORN_SESSION` propio y un corte de 120 s (`timeout 120 unicorn "$@"`).
- El bloque "Unicorn usage guide" es el contenido de [`skills/unicorn/SKILL.md`](../../../skills/unicorn/SKILL.md) sin el encabezado YAML.

Para las variantes de referencia se cambia solo la primera regla:

- **A (búsqueda nativa):** usar solo las herramientas nativas de búsqueda y lectura de la herramienta (Grep, Glob y Read en Claude Code).
- **C (delegación):** delegar la búsqueda en un subagente explorador, si la herramienta lo tiene.

```text
You are answering a question about the codebase at <REPO> (run commands from that directory).

Rules (benchmark, follow strictly):
- To find code use ONLY the `unicorn` CLI, invoked by this exact path: "<UNICORN>" (below written as `unicorn`). Do NOT use Grep, Glob, find, ls, rg, grep, cat or an explore agent. Do not spawn agents.
- You may use the Read tool only for line ranges that unicorn reported (use offset/limit, never whole files).
- Never read `.claude/`, `.agents/`, or `.env*` files.
- Be efficient: stop when you can answer the question with file:line citations.

Unicorn usage guide (skill):
<contenido de skills/unicorn/SKILL.md>

Question: "<PREGUNTA>"

Final answer format:
1. The answer, concise, with file:line citations.
2. A last section "METRICS": number of unicorn calls; number of Read calls; any unicorn call slower than ~20 s (with its time) or that printed `SEMANTIC: timeout`; and how many fragment headers (`path:a-b`) you received more than once across all unicorn outputs (repeated fragments).
```
