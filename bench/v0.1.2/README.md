# Corridas de desarrollo con Unicorn 0.1.2 (2026-11-30)

> **No son resultados definitivos.** Son la primera pasada del kit sobre llama.cpp y se usan para mejorar Unicorn. Al correr hubo errores del corrector (q04, q10, q11 y w03), que ya están corregidos en `questions.json`, y la skill era la versión vieja. No se citan en los README como resultado de Unicorn.

Resumen y conclusiones: [`.litespec/docs/bench-dev/v0.1.2.md`](../../.litespec/docs/bench-dev/v0.1.2.md).

| Agente · modelo | Datos | Notas |
|---|---|---|
| Claude Code · Opus 5.5 | [CSV](2026-12-01-claude-claude-opus-5-5-windows-3fa767.csv) · [informe](2026-12-01-claude-claude-opus-5-5-windows-3fa767.md) | [notas](notas-claude-opus-5-5.md) |
| Claude Code · Sonnet 5.5 | [CSV](2026-11-30-claude-claude-sonnet-5-5-windows-3fa767.csv) | [notas](notas-claude-sonnet-5-5.md) · [propuestas](propuestas-mejoras-claude-sonnet.md) |
| Codex · gpt-6.2-sol | [CSV](2026-11-30-codex-gpt-6.2-sol-windows-3fa767.csv) · [informe](2026-11-30-codex-gpt-6.2-sol-windows-3fa767.md) | [revisión](2026-11-30-codex-gpt-6.2-sol-windows-3fa767-revision.md) |
| opencode · beam-free | [CSV completo, sin web](2026-12-01-opencode-opencode-beam-free-windows-3fa767.csv) · [CSV manual, 3 preguntas](2026-11-30-opencode-opencode-beam-free-windows-3fa767.csv) | Cancelada antes de las preguntas web. Las filas no tienen nota. |
| MiniMax Code · M3.1-Flash | [CSV, piloto de 1 pregunta](2026-11-30-minimax-cli-minimax-minimax-m3.1-flash-windows-3fa767.csv) | [notas](notas-minimax-m3.1-flash.md) |

Tabla central: [`summary.md`](summary.md) / [`summary.csv`](summary.csv). Los enlaces a `../work/` apuntan a los transcripts locales, que están fuera de git.

Las corridas nuevas van a `bench/results/`. Esta carpeta no se regenera.
