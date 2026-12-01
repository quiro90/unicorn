# Resultados

Medianas por corrida. Correctas = ok / calificadas. Cada variante se lee contra la nativa del mismo agente y modelo.

### claude · claude-sonnet-5-5

2.1.332 (Claude Code) · unicorn unicorn 0.1.2 · corpus 171527522610 · 1 máquina(s) · 1 fecha(s)

#### Código (reproducibles)

| variante | n | correctas | tok in | tok out | tok caché | costo USD | tiempo s | turnos | herram. | unicorn |
|---|---|---|---|---|---|---|---|---|---|---|
| mixed | 14 | 13/14 (1 parc.) | 6 | 668 | 34931 | 0.0201 | 13.1 | 3 | 2 | 3 |
| unicorn | 14 | 13/14 (1 parc.) | 6 | 573 | 25313 | 0.0182 | 13.8 | 3 | 2 | 3 |

| pregunta | native | mixed | unicorn |
|---|---|---|---|
| q01 (definition) | — | 1/1 · 4 tok · 10.1 s | 1/1 · 4 tok · 11.6 s |
| q02 (definition) | — | 1/1 · 6 tok · 13.3 s | 1/1 · 6 tok · 13.7 s |
| q03 (value) | — | 1/1 · 6 tok · 12.3 s | 1/1 · 4 tok · 10.3 s |
| q04 (value) | — | 1/1 · 8 tok · 12.2 s | 1/1 · 8 tok · 11.7 s |
| q05 (flow) | — | 1/1 · 6 tok · 16.1 s | 1/1 · 8 tok · 18.4 s |
| q06 (flow) | — | 1/1 · 6 tok · 16.4 s | 1/1 · 6 tok · 17.1 s |
| q07 (concept) | — | 1/1 · 14 tok · 29.8 s | 1/1 · 10 tok · 31.5 s |
| q08 (concept) | — | 1/1 · 6 tok · 16.4 s | 1/1 · 6 tok · 14.8 s |
| q09 (docs-vs-code) | — | 1/1 · 6 tok · 12.9 s | 1/1 · 4 tok · 10.1 s |
| q10 (build) | — | 1/1 · 6 tok · 12.1 s | 1/1 · 6 tok · 15.2 s |
| q11 (no-evidence) | — | 0/1 (1 parc.) · 8 tok · 16.8 s | 0/1 (1 parc.) · 8 tok · 13.9 s |
| q12 (files) | — | 1/1 · 6 tok · 13.4 s | 1/1 · 6 tok · 14.1 s |
| q13 (files) | — | 1/1 · 8 tok · 12.2 s | 1/1 · 4 tok · 9.3 s |
| q14 (big-file) | — | 1/1 · 6 tok · 11.2 s | 1/1 · 6 tok · 12.6 s |

#### Web (no reproducibles)

| variante | n | correctas | tok in | tok out | tok caché | costo USD | tiempo s | turnos | herram. | unicorn |
|---|---|---|---|---|---|---|---|---|---|---|
| mixed | 3 | 2/2 (1 rev.) | 6 | 654 | 33023 | 0.0186 | 13.9 | 3 | 2 | 0 |
| unicorn | 3 | 2/2 (1 rev.) | 10 | 893 | 48736 | 0.0345 | 18.2 | 5 | 4 | 4 |

