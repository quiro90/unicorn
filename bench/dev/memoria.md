# Memoria de archivos (2026-12-04)

Medición mínima del cambio [unicorn-memoria-archivos](../../.litespec/archived/2612041420-unicorn-memoria-archivos/spec.md), sin agentes, con los historiales locales del usuario (Windows, compilación debug). Los historiales no salieron de la PC; acá solo hay números.

## Exploración real

`unicorn memory explore` con `UNICORN_HOME` temporal: 280 historiales (Claude Code en dos perfiles y Codex), 1.319 turnos, 35 proyectos, 100 commits nuevos. **87 s** en debug. Base resultante: **1,3 MB** (el tope por defecto es 300 MB).

## Acierto de la línea (`admin memory-eval --days 7`)

Aprende de lo anterior a hace 7 días; prueba con los 273 turnos posteriores que tocaron 2 archivos o más. "Ahorradas" = el archivo correcto estaba en la línea y el agente recién lo tocó como 3.º archivo o después.

| Variante | Línea mostrada | Aciertos (de las mostradas) | Ahorradas |
|---|---|---|---|
| Solo Git | 6 (2,2 %) | 1 (16,7 %) | 1 |
| Solo uso | 36 (13,2 %) | 22 (61,1 %) | 13 |
| **Ambos** | **38 (13,9 %)** | **24 (63,2 %)** | **14** |

Lectura: la línea aparece poco (1 de cada 7 turnos) y, cuando aparece, acierta casi 2 de 3 veces **sin** la verificación por contenido, que en uso real la filtra todavía más. El uso real de los agentes es lo que aporta; Git solo suma poco en estos repos (pocos commits). Se deja activa por defecto con los umbrales del paso 03 (`MIN_SEEN` 2, `MIN_SCORE` 1, búsquedas usadas 2 veces).

## Latencia en caliente

Debug, misma consulta `rg` diez veces, con la base real:

- Antes de ajustar: ~80 ms para la sugerencia (abrir en lectura y escritura recreaba el WAL; se comprobaban 16 candidatos repetidos sobre 16 KB cada uno).
- Después (solo lectura, sin repetidos, primero la ruta, como mucho 8): **~43 ms en debug**, de los que ~16 ms son abrir SQLite sin optimizar.

Release (tiempo de la sugerencia medido dentro del proceso, 4 consultas distintas × 8 rondas, con el estado de repetición borrado en cada ronda):

| Ajuste | p50 | p95 | Máx. |
|---|---|---|---|
| 16 KB por candidato, hasta 8 | 4,2 ms | 13,4 ms | 19,1 ms |
| **4 KB por candidato, hasta 6** | **3,6 ms** | **5,9 ms** | 21,3 ms (primera, en frío) |

Desglose típico: abrir la base ~1 ms (14 ms en frío), candidatos ~1 ms, comprobar 6 candidatos ~1 ms cada uno con 16 KB. De punta a punta, `rg` con y sin base no se distingue del ruido (±10 ms sobre ~200 ms). La exploración en release tardó 64 s.

**Hook:** ~85 ms por llamada en Windows (un `Bash`, ~99 ms), casi todo lanzar el proceso. Pasa los 15 ms del spec: `Read` salió del matcher; las ediciones siguen.

**Sin medir:** la variante de ranking. Queda para el bench intensivo.
