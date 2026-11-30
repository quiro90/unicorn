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

Historia: [unicorn-mvp](../archived/2611282000-unicorn-mvp/spec.md), con las fases 1–3 (CLI, skill y MVP avanzado), archivado el 2026-11-28; [unicorn-mcp](../archived/2611282049-unicorn-mcp/spec.md) (servidor MCP), archivado el mismo día; [unicorn-installer](../archived/2611290050-unicorn-installer/spec.md) (instalador), archivado el 2026-11-29; [unicorn-sources](../archived/2611291412-unicorn-sources/spec.md) (fuentes web y MCP externos, `read`, keys seguras), archivado el 2026-11-29; [unicorn-context-eval](../archived/2611292342-unicorn-context-eval/spec.md) (calidad del contexto: COVERAGE visible, tokens reales, extractos, constantes, `TRY`, guía), archivado el 2026-11-29.

## Próximos cambios (usuario, 2026-11-28)

Cada uno lleva su propio spec, en este orden.

1. ~~MCP local~~: **hecho.** `unicorn mcp`, archivado en [unicorn-mcp](../archived/2611282049-unicorn-mcp/spec.md); detalle en [cli.md](cli.md). Falta probarlo en Codex y Copilot (lo hará el usuario).
2. ~~Instalador~~: **hecho.** Archivado en [unicorn-installer](../archived/2611290050-unicorn-installer/spec.md); el detalle está en [instalador.md](instalador.md).
3. **Publicación.** El CI compila unicorn y el instalador que lo incluye, por sistema operativo (llama.cpp no se compila de forma cruzada). `build.ps1` solo cubre el sistema actual. El push a git se hace al terminar.
4. **Medición semántica.** `eval` con potion y Qwen, y la prueba con opencode y un modelo pequeño. Sin fecha; el formato a seguir está en `bench/BENCHMARKS.md`.
5. ~~Calidad del contexto~~: **hecho**, archivado en [unicorn-context-eval](../archived/2611292342-unicorn-context-eval/spec.md) (COVERAGE visible, tokens/2.4, extractos, constantes por nombre, `TRY`, skill más clara; −18 % de costo con Sonnet en desarrollo y −27 % en reservadas).
6. **`unicorn-agent-controls`** (usuario, 2026-11-29; propuesto, [spec](../specs/unicorn-agent-controls/spec.md)): herramientas explícitas para la IA, sin reglas internas: `--exclude`/`--include` confiables con cualquier forma de ruta y línea `FILTER`, `--only code|docs|tests|config`, `--kind`, `--must`/`--not`, `--prefer` y `--near archivo:línea` (siembra el grafo). Cada flag se conserva solo si la medición lo respalda. Va antes del recall semántico.
7. **`unicorn-semantic-recall`** (usuario, 2026-11-29): índice de vectores rápido y efectivo, con potion, construido a lo sumo una vez e incremental por archivo (o por partes a medida que se pregunta), para recuperar lo que el léxico no trae en el top 30. Medir primero el tiempo de indexación con potion en un repo mediano; Qwen queda descartado para indexar todo (ver [semantica.md](semantica.md)).
8. **Idea futura:** `defs` (dónde se define cada identificador que nombra un doc entregado) con una búsqueda en lote por el índice; descartado por latencia en `unicorn-context-eval` (paso 07).
