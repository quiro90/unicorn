# Resultados

Medianas por corrida. Correctas = ok / calificadas. Cada variante se lee contra la nativa del mismo agente y modelo.

### claude · claude-sonnet-5-5

2.1.332 (Claude Code) · unicorn unicorn 0.1.2 · corpus 171527522610 · 1 máquina(s) · 1 fecha(s)

#### Código (reproducibles)

| variante | n | correctas | tok in | tok out | tok caché | costo USD | tiempo s | turnos | herram. | unicorn |
|---|---|---|---|---|---|---|---|---|---|---|
| mixed | 14 | 13/14 (1 parc.) | 6 | 652 | 34678 | 0.0299 | 12.7 | 3 | 2 | 2 |
| unicorn | 14 | 12/14 (1 parc.) | 6 | 632 | 25940 | 0.0296 | 13.7 | 3 | 2 | 3 |

| pregunta | native | mixed | unicorn |
|---|---|---|---|
| q01 (definition) | — | 1/1 · 4 tok · 9.2 s | 0/1 · 6 tok · 16.1 s |
| q02 (definition) | — | 1/1 · 6 tok · 14.3 s | 1/1 · 6 tok · 15.9 s |
| q03 (value) | — | 1/1 · 4 tok · 9.8 s | 1/1 · 6 tok · 13.4 s |
| q04 (value) | — | 1/1 · 6 tok · 9.6 s | 1/1 · 8 tok · 11.7 s |
| q05 (flow) | — | 1/1 · 8 tok · 19.4 s | 1/1 · 6 tok · 13.1 s |
| q06 (flow) | — | 1/1 · 6 tok · 18.0 s | 1/1 · 12 tok · 27.7 s |
| q07 (concept) | — | 1/1 · 10 tok · 24.4 s | 1/1 · 12 tok · 30.6 s |
| q08 (concept) | — | 1/1 · 6 tok · 13.3 s | 1/1 · 6 tok · 14.1 s |
| q09 (docs-vs-code) | — | 1/1 · 8 tok · 16.1 s | 1/1 · 8 tok · 16.2 s |
| q10 (build) | — | 1/1 · 6 tok · 11.8 s | 1/1 · 6 tok · 13.3 s |
| q11 (no-evidence) | — | 0/1 (1 parc.) · 8 tok · 14.5 s | 0/1 (1 parc.) · 6 tok · 13.1 s |
| q12 (files) | — | 1/1 · 4 tok · 11.2 s | 1/1 · 4 tok · 11.3 s |
| q13 (files) | — | 1/1 · 4 tok · 9.5 s | 1/1 · 4 tok · 9.6 s |
| q14 (big-file) | — | 1/1 · 6 tok · 12.1 s | 1/1 · 10 tok · 15.5 s |

#### Web (no reproducibles)

| variante | n | correctas | tok in | tok out | tok caché | costo USD | tiempo s | turnos | herram. | unicorn |
|---|---|---|---|---|---|---|---|---|---|---|
| mixed | 3 | 2/2 (1 rev.) | 6 | 665 | 33076 | 0.0305 | 15.7 | 3 | 2 | 0 |
| unicorn | 3 | 2/2 (1 rev.) | 8 | 672 | 36869 | 0.0412 | 15.2 | 4 | 3 | 5 |

