# Resultados

Medianas por corrida. Correctas = ok / calificadas. Cada variante se lee contra la nativa del mismo agente y modelo.

### claude · claude-sonnet-5-5

2.1.332 (Claude Code) · unicorn unicorn 0.1.2 · corpus 171527522610 · 1 máquina(s) · 1 fecha(s)

#### Código (reproducibles)

| variante | n | correctas | tok in | tok out | tok caché | costo USD | tiempo s | turnos | herram. | unicorn |
|---|---|---|---|---|---|---|---|---|---|---|
| native | 14 | 14/14 | 6 | 861 | 31358 | 0.0308 | 11.6 | 4 | 3 | 0 |
| mixed | 14 | 13/14 (1 parc.) | 6 | 567 | 34518 | 0.0283 | 11.5 | 3 | 2 | 2 |
| unicorn | 14 | 13/14 (1 parc.) | 6 | 586 | 25380 | 0.0272 | 13.1 | 3 | 2 | 2 |

| pregunta | native | mixed | unicorn |
|---|---|---|---|
| q01 (definition) | 1/1 · 6 tok · 11.7 s | 1/1 · 4 tok · 11.2 s | 1/1 · 4 tok · 11.7 s |
| q02 (definition) | 1/1 · 6 tok · 9.0 s | 1/1 · 6 tok · 11.7 s | 1/1 · 6 tok · 16.3 s |
| q03 (value) | 1/1 · 4 tok · 10.5 s | 1/1 · 4 tok · 10.5 s | 1/1 · 4 tok · 10.2 s |
| q04 (value) | 1/1 · 4 tok · 8.9 s | 1/1 · 6 tok · 10.0 s | 1/1 · 8 tok · 11.2 s |
| q05 (flow) | 1/1 · 10 tok · 18.4 s | 1/1 · 12 tok · 22.8 s | 1/1 · 8 tok · 18.5 s |
| q06 (flow) | 1/1 · 8 tok · 21.0 s | 1/1 · 8 tok · 18.8 s | 1/1 · 8 tok · 20.8 s |
| q07 (concept) | 1/1 · 6 tok · 13.8 s | 1/1 · 10 tok · 23.9 s | 1/1 · 8 tok · 22.1 s |
| q08 (concept) | 1/1 · 6 tok · 14.8 s | 1/1 · 6 tok · 20.5 s | 1/1 · 6 tok · 17.1 s |
| q09 (docs-vs-code) | 1/1 · 6 tok · 13.1 s | 1/1 · 6 tok · 11.0 s | 1/1 · 6 tok · 13.2 s |
| q10 (build) | 1/1 · 6 tok · 12.1 s | 1/1 · 6 tok · 11.4 s | 1/1 · 6 tok · 13.2 s |
| q11 (no-evidence) | 1/1 · 6 tok · 10.8 s | 0/1 (1 parc.) · 8 tok · 14.8 s | 0/1 (1 parc.) · 8 tok · 13.0 s |
| q12 (files) | 1/1 · 4 tok · 9.1 s | 1/1 · 4 tok · 8.3 s | 1/1 · 4 tok · 12.1 s |
| q13 (files) | 1/1 · 4 tok · 10.2 s | 1/1 · 4 tok · 8.8 s | 1/1 · 4 tok · 9.5 s |
| q14 (big-file) | 1/1 · 6 tok · 11.5 s | 1/1 · 6 tok · 12.5 s | 1/1 · 6 tok · 10.9 s |

#### Web (no reproducibles)

| variante | n | correctas | tok in | tok out | tok caché | costo USD | tiempo s | turnos | herram. | unicorn |
|---|---|---|---|---|---|---|---|---|---|---|
| native | 3 | 2/2 (1 rev.) | 6 | 706 | 29478 | 0.0214 | 15.6 | 3 | 2 | 0 |
| mixed | 3 | 2/2 (1 rev.) | 6 | 598 | 32897 | 0.0278 | 13.4 | 3 | 2 | 0 |
| unicorn | 3 | 2/2 (1 rev.) | 6 | 620 | 26216 | 0.0346 | 12.4 | 3 | 2 | 2 |

