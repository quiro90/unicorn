# Resultados

Medianas por corrida. Correctas = ok / calificadas. Cada variante se lee contra la nativa del mismo agente y modelo.

### claude · claude-opus-5-5

2.1.332 (Claude Code) · unicorn unicorn 0.1.2 · corpus 171527522610 · 1 máquina(s) · 1 fecha(s)

#### Código (reproducibles)

| variante | n | correctas | tok in | tok out | tok caché | costo USD | tiempo s | turnos | herram. | unicorn |
|---|---|---|---|---|---|---|---|---|---|---|
| native | 42 | 40/42 (2 parc.) | 7 | 1123 | 36860 | 0.0573 | 15.2 | 4 | 3 | 0 |
| mixed | 42 | 39/42 (3 parc.) | 7 | 1002 | 41845 | 0.0607 | 14.8 | 4 | 3 | 0 |
| unicorn | 42 | 41/42 (1 parc.) | 8 | 1025 | 35704 | 0.0833 | 17.0 | 4 | 3 | 3 |

#### Web (no reproducibles)

| variante | n | correctas | tok in | tok out | tok caché | costo USD | tiempo s | turnos | herram. | unicorn |
|---|---|---|---|---|---|---|---|---|---|---|
| native | 9 | 7/7 (2 rev.) | 8 | 1124 | 40909 | 0.0636 | 20.8 | 4 | 3 | 0 |
| mixed | 9 | 7/7 (2 rev.) | 8 | 1022 | 45592 | 0.0682 | 20.1 | 4 | 3 | 0 |
| unicorn | 9 | 7/7 (2 rev.) | 16 | 2055 | 89529 | 0.1254 | 39.6 | 8 | 7 | 9 |

### claude · claude-sonnet-5-5

2.1.332 (Claude Code) · unicorn unicorn 0.1.2 · corpus 171527522610 · 1 máquina(s) · 1 fecha(s)

#### Código (reproducibles)

| variante | n | correctas | tok in | tok out | tok caché | costo USD | tiempo s | turnos | herram. | unicorn |
|---|---|---|---|---|---|---|---|---|---|---|
| native | 43 | 43/43 | 6 | 945 | 31924 | 0.0267 | 13.3 | 4 | 3 | 0 |
| mixed | 43 | 43/43 | 6 | 691 | 34831 | 0.0244 | 12.8 | 3 | 2 | 1 |
| unicorn | 43 | 43/43 | 6 | 767 | 29160 | 0.0291 | 16.4 | 3 | 2 | 3 |

#### Web (no reproducibles)

| variante | n | correctas | tok in | tok out | tok caché | costo USD | tiempo s | turnos | herram. | unicorn |
|---|---|---|---|---|---|---|---|---|---|---|
| native | 9 | 8/9 | 6 | 754 | 29538 | 0.0216 | 15.9 | 3 | 2 | 0 |
| mixed | 9 | 8/9 | 6 | 694 | 33117 | 0.0248 | 15.8 | 3 | 2 | 0 |
| unicorn | 9 | 2/9 | 12 | 1125 | 51826 | 0.0312 | 26.2 | 6 | 5 | 5 |

### codex · gpt-6.2-sol

codex-cli 0.172.0 · unicorn unicorn 0.1.2 · corpus 171527522610 · 1 máquina(s) · 1 fecha(s)

#### Código (reproducibles)

| variante | n | correctas | tok in | tok out | tok caché | costo USD | tiempo s | turnos | herram. | unicorn |
|---|---|---|---|---|---|---|---|---|---|---|
| native | 42 | 39/42 (3 parc.) | 11502 | 460 | 113920 | — | 29.0 | — | 4 | 0 |
| mixed | 42 | 41/42 (1 parc.) | 12836 | 482 | 137856 | — | 29.7 | — | 5 | 2 |
| unicorn | 42 | 40/42 (2 parc.) | 16693 | 548 | 187776 | — | 37.1 | — | 7 | 8 |

#### Web (no reproducibles)

| variante | n | correctas | tok in | tok out | tok caché | costo USD | tiempo s | turnos | herram. | unicorn |
|---|---|---|---|---|---|---|---|---|---|---|
| native | 9 | 3/3 (6 rev.) | 19124 | 580 | 153856 | — | 32.4 | — | 4 | 0 |
| mixed | 9 | 3/3 (6 rev.) | 17419 | 458 | 124288 | — | 25.2 | — | 3 | 0 |
| unicorn | 9 | 3/3 (6 rev.) | 17590 | 1506 | 341888 | — | 66.3 | — | 12 | 19 |

### minimax-cli · minimax/MiniMax-M3.1-Flash

0.8.0 · unicorn unicorn 0.1.2 · corpus 171527522610 · 1 máquina(s) · 1 fecha(s)

#### Código (reproducibles)

| variante | n | correctas | tok in | tok out | tok caché | costo USD | tiempo s | turnos | herram. | unicorn |
|---|---|---|---|---|---|---|---|---|---|---|
| native | 1 | 1/1 | 13539 | 1790 | 53540 | — | 40.3 | 2 | 9 | 0 |
| mixed | 1 | 1/1 | 20241 | 2367 | 44286 | — | 52.3 | 3 | 6 | 0 |
| unicorn | 1 | 1/1 | 27220 | 4713 | 269952 | — | 198.5 | 2 | 24 | 23 |

### opencode · opencode/beam-free

 · unicorn unicorn 0.1.2 · corpus 171527522610 · 1 máquina(s) · 2 fecha(s)

#### Código (reproducibles)

| variante | n | correctas | tok in | tok out | tok caché | costo USD | tiempo s | turnos | herram. | unicorn |
|---|---|---|---|---|---|---|---|---|---|---|
| native | 17 | 3/3 (14 sin nota) | 35185 | 922 | 69664 | 0.0000 | 30.0 | 6 | 6 | 0 |
| mixed | 17 | 3/3 (14 sin nota) | 45014 | 1360 | 98208 | 0.0000 | 34.8 | 10 | 8 | 2 |
| unicorn | 17 | 3/3 (14 sin nota) | 57202 | 1605 | 177888 | 0.0000 | 60.5 | 12 | 12 | 12 |

