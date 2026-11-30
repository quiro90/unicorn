# Benchmarks

> **Estado:** pruebas de desarrollo, no resultados definitivos. La medición comparativa final (varios agentes y corridas) va en el cambio `unicorn-final-eval`.

## Dónde está todo

- Medición final (kit portable, en curso): [`bench/`](../../bench/README.md), sobre llama.cpp en un commit fijo; ver [`unicorn-final-eval`](../specs/unicorn-final-eval/spec.md).
- Bench de desarrollo (archivado): [`bench-dev/BENCHMARKS.md`](bench-dev/BENCHMARKS.md) con objetivo, método y resultados, y `bench-dev/results/*.csv`, una fila por agente o por corrida.
- `unicorn eval <queries.json>`: calcula R@10, MRR y nDCG@10 sobre la lista completa.
- Consultas públicas: [`tests/fixtures/basic-queries.json`](../../tests/fixtures/basic-queries.json).
- Consultas privadas: `bench/*.local.*`, fuera de git.

## Cómo se calcula el costo con agentes

Costo = suma del contexto en cada turno ≈ (llamadas + 1) · (54k + contexto final) / 2.

Para comparar con otras herramientas (Codex, Copilot), cada una se mide contra su propia variante nativa.

## Resultados

Claude Code con Sonnet, tareas de flujo T5–T7 (v0.1.0):

| Variante | Tareas resueltas | Costo frente a Grep/Read |
|---|---|---|
| Unicorn léxico | 3/3 | 57 % |
| Unicorn con Qwen | 3/3 (la respuesta más completa, el doble de tiempo) | 56 % |
| Unicorn con potion | 2/3 | 48 % |
| Explore | 3/3 (leyó un `.env`) | 56 % |

- En búsquedas puntuales, Unicorn no ahorraba: costó +40 % en el paso 07c.
- `eval` léxico en puchiapp con sinónimos: R@10 0.80, MRR 0.56. Por eso los sinónimos quedaron activos por defecto.
- Pendiente: `eval` semántico.

### Calidad del contexto (`unicorn-context-eval`, 2026-11-29)

Segundo corpus privado (Flutter + Rust), 9 preguntas de desarrollo y 4 reservadas, agentes Sonnet (base de contexto 50.1k, una corrida por caso).

| Variante | Correctas dev | Búsquedas dev | Costo dev | Costo reservadas |
|---|---|---|---|---|
| base | 8/9 + 1 parcial | 34 | 100 % | 100 % (4/4) |
| solo skill nueva | 8/9 + 1 parcial | 32 | 98 % | — |
| solo salida nueva | 9/9 | 36 | 91 % | — |
| todo | 8/9 + 1 parcial | 24 | 82 % | 73 % (4/4) |

- Sin agentes (A): COVERAGE ✓ no visibles 30 % → 0; tokens estimados −43 % → real; constantes por nombre −86 % tokens con más decisivas visibles; regex con extractos −27 % tokens.
- El parcial de "todo" (flujo Dart → Rust) gastó 56 % menos que base, pero omitió un paso del lado Dart.
- Recall: en 5 de 13 preguntas lo decisivo quedaba fuera del top 30 léxico → próximo cambio `unicorn-semantic-recall`.

Detalle: [unicorn-context-eval](../archived/2611292342-unicorn-context-eval/spec.md) y [`bench-dev/BENCHMARKS.md`](bench-dev/BENCHMARKS.md).

Detalle (MVP): pasos [06](../archived/2611282000-unicorn-mvp/06-eval-benchmark.md), [07c](../archived/2611282000-unicorn-mvp/07c-benchmark-agentes.md) y [13](../archived/2611282000-unicorn-mvp/13-cierre-fase3.md).
