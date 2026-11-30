# Unicorn: documentación viva

Unicorn es una CLI en Rust que recupera fragmentos originales de un proyecto, con un presupuesto de tokens, para agentes de IA. No usa LLM generativos.

| Nota | Para qué sirve |
|---|---|
| [cli.md](cli.md) | Contrato de la CLI: comandos, defaults, salida, límites y exclusiones. |
| [busqueda.md](busqueda.md) | Cómo se recupera y ordena: ruteo, scoring, grafo y familias, expansión, índice y memoria. |
| [fuentes.md](fuentes.md) | Fuentes externas: web, MCP de los clientes, `read`, caché, índice y `sources.toml`. |
| [semantica.md](semantica.md) | Motores semánticos opcionales (potion y Qwen), `config.toml` y compilación nativa. |
| [benchmarks.md](benchmarks.md) | Qué se midió, dónde están los datos y qué se concluyó. |
| [instalador.md](instalador.md) | Instalador Go: compilación, flujo, modelos, skill por motor, MCP por cliente, perfiles, registro y desinstalación. |

Historia: [unicorn-agent-controls](../archived/2611301337-unicorn-agent-controls/spec.md) (controles para la IA, `files`, `read` con ubicación; v0.1.2), archivado el 2026-11-30; [unicorn-mvp](../archived/2611282000-unicorn-mvp/spec.md), con las fases 1–3 (CLI, skill y MVP avanzado), archivado el 2026-11-28; [unicorn-mcp](../archived/2611282049-unicorn-mcp/spec.md) (servidor MCP), archivado el mismo día; [unicorn-installer](../archived/2611290050-unicorn-installer/spec.md) (instalador), archivado el 2026-11-29; [unicorn-sources](../archived/2611291412-unicorn-sources/spec.md) (fuentes web y MCP externos, `read`, keys seguras), archivado el 2026-11-29; [unicorn-context-eval](../archived/2611292342-unicorn-context-eval/spec.md) (calidad del contexto: COVERAGE visible, tokens reales, extractos, constantes, `TRY`, guía), archivado el 2026-11-29.

## Próximos cambios (usuario, 2026-11-28)

Cada uno lleva su propio spec, en este orden.

1. ~~MCP local~~: **hecho.** `unicorn mcp`, archivado en [unicorn-mcp](../archived/2611282049-unicorn-mcp/spec.md); detalle en [cli.md](cli.md). Falta probarlo en Codex y Copilot (lo hará el usuario).
2. ~~Instalador~~: **hecho.** Archivado en [unicorn-installer](../archived/2611290050-unicorn-installer/spec.md); el detalle está en [instalador.md](instalador.md).
3. **Publicación.** El CI compila unicorn y el instalador que lo incluye, por sistema operativo (llama.cpp no se compila de forma cruzada). `build.ps1` solo cubre el sistema actual. El push a git se hace al terminar.
4. **Medición semántica.** `eval` con potion y Qwen, y la prueba con opencode y un modelo pequeño. Sin fecha; el formato a seguir está en `bench/BENCHMARKS.md`.
5. ~~Calidad del contexto~~: **hecho**, archivado en [unicorn-context-eval](../archived/2611292342-unicorn-context-eval/spec.md) (COVERAGE visible, tokens/2.4, extractos, constantes por nombre, `TRY`, skill más clara; −18 % de costo con Sonnet en desarrollo y −27 % en reservadas).
6. ~~Controles para la IA~~: **hecho**, archivado en [unicorn-agent-controls](../archived/2611301337-unicorn-agent-controls/spec.md) (v0.1.2): `--include`/`--exclude` confiables con carpetas y `FILTER`, `--kind`, `--must`/`--not`, `--prefer`, `--near`, `--regex`, `--max-chars`, comandos `unicorn files` y `read` con ubicación (`:línea`, `:a-b`, `#nombre`), `--help`, skill y MCP agrupados; `--only` se descartó.
7. **`unicorn-final-eval`** (usuario, 2026-11-30; sin spec todavía): medición final comparativa, después de `agent-controls`. Agentes: Claude Code, Codex, opencode (GLM de z.ai) y MiniMax Code (usuario, 2026-11-30), sobre todo los que no tienen búsqueda indexada propia. Por agente, mismo modelo, misma pregunta y consigna, sesión limpia; solo cambian las herramientas: las nativas del agente frente a Unicorn. Escenarios: contenido, archivos por nombre, partes de archivos grandes y web. Se miden efectividad (contra datos fijados antes), tiempo, tokens y costo, con varias corridas. Corpus: pixan_art (grande), `Desarrollo/liteSpec` (chico) y 2–3 preguntas sobre una carpeta acotada de `C:/Program Files`; sin Documentos. Objetivo del usuario: mostrar a Unicorn de buena forma sin desmerecer a nadie. Se publican también los casos donde no gana.
8. **`unicorn-semantic-recall`** (usuario, 2026-11-29): índice de vectores rápido y efectivo, con potion, construido a lo sumo una vez e incremental por archivo (o por partes a medida que se pregunta), para recuperar lo que el léxico no trae en el top 30. Medir primero el tiempo de indexación con potion en un repo mediano; Qwen queda descartado para indexar todo (ver [semantica.md](semantica.md)).
9. **Idea futura:** `defs` (dónde se define cada identificador que nombra un doc entregado) con una búsqueda en lote por el índice; descartado por latencia en `unicorn-context-eval` (paso 07).
10. **Idea futura: sugerencias en la salida** (usuario, 2026-11-30; spec propio): que Unicorn sugiera un flag con `TRY:` (por ejemplo `--exclude` si se llegó al límite de archivos, o si el mismo patrón se repite en muchas carpetas) solo a partir de señales objetivas; juzgar si un resultado sirve sigue siendo de la IA. Motivo: en B los agentes casi no usaron los flags nuevos aunque la skill los nombra. Requiere definir las reglas antes de implementar.
