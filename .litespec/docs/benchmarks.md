# Benchmarks

## Dónde está todo

- `bench/BENCHMARKS.md`: objetivo, método y resultados.
- `bench/results/*.csv`: una fila por agente o por corrida.
- `unicorn eval <queries.json>`: calcula R@10, MRR y nDCG@10 sobre la lista completa.
- Consultas públicas: `bench/fixtures-basic.json`.
- Consultas privadas: `bench/*.local.*`, fuera de git.

## Cómo se calcula el costo con agentes

Costo = suma del contexto en cada turno ≈ (llamadas + 1) · (54k + contexto final) / 2.

Para comparar con otras herramientas (Codex, Copilot), cada una se mide contra su propia variante nativa.

## Resultados

Claude Code con Sonnet, tareas de flujo T5–T7:

| Variante | Tareas resueltas | Costo frente a Grep/Read |
|---|---|---|
| Unicorn léxico | 3/3 | 57 % |
| Unicorn con Qwen | 3/3 (la respuesta más completa, el doble de tiempo) | 56 % |
| Unicorn con potion | 2/3 | 48 % |
| Explore | 3/3 (leyó un `.env`) | 56 % |

- En búsquedas puntuales, Unicorn no ahorraba: costó +40 % en el paso 07c.
- `eval` léxico en puchiapp con sinónimos: R@10 0.80, MRR 0.56. Por eso los sinónimos quedaron activos por defecto.
- Pendiente: `eval` semántico.

Detalle: pasos [06](../archived/2611282000-unicorn-mvp/06-eval-benchmark.md), [07c](../archived/2611282000-unicorn-mvp/07c-benchmark-agentes.md) y [13](../archived/2611282000-unicorn-mvp/13-cierre-fase3.md).
