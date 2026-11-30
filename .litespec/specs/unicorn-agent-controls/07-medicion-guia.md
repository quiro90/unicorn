# 07 Medición y guía

**Resultado:** se sabe qué controles sirven a un agente real y la skill/MCP enseñan solo esos, sin pasar de 25 líneas.

- A (sin agentes): consolidar en `bench/results/contexto-A.csv` las mediciones de los pasos 02–06 (filas `controls-*`), con `bench/visible.py` sobre `bench/context-eval.local.json`.
- Guía: una línea en `skills/unicorn/SKILL.md` y en `SEARCH_GUIDE` (`mcp.rs`) con los flags conservados, del estilo "Narrow: `--exclude dir/,*.md` · `--only code` · `--kind const` · `--must T` · `--near file:line` (what you are reading)". Compactar otras líneas para seguir en ≤25.
- B opcional (con OK del usuario antes de lanzar, indicando el número de corridas): Sonnet, 9 dev con la skill nueva contra la "todo" de `unicorn-context-eval` (`bench/results/contexto-B.csv`), mismo protocolo (`bench/prompt-contexto.md`).

## Tareas

- [ ] Filas de A por flag; decisión registrada (conservado o descartado y por qué) en cada paso.
- [ ] Skill, `SEARCH_GUIDE`, README EN/ES con los conservados; `TestRepoSkillTemplate` en verde.
- [ ] B si el usuario lo autoriza; `bench/BENCHMARKS.md` y `.litespec/docs/benchmarks.md`.
- [ ] `.litespec/docs/cli.md` y `busqueda.md` con el contrato final; `index.md` marca el cambio como hecho.

## Aceptación

- Ningún flag en la skill sin una medición que lo respalde. Checks globales en verde.
