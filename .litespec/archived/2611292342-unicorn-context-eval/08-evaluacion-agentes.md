# 08 Evaluación con agentes (B)

**Resultado:** se sabe, por pregunta, si las mejoras bajan el costo de la tarea completa sin empeorar la corrección, también en las preguntas reservadas.

- Protocolo de spec.md (Haiku, `bench/prompt-contexto.md`, envoltorio con log, base de contexto 50.0k). Un binario por variante (`unicorn-<variante>.exe`), con su skill renderizada.
- Variantes (máximo 3, una mejora por vez contra la base):
  1. **guía**: solo el paso 02.
  2. **salida**: pasos 03–07 que pasaron A, con la skill vieja (para separar el efecto de la guía).
  3. **todo**: guía + salida.
- Corridas: 9 dev por variante (27). Las 4 reservadas con base y con la mejor variante (8). Repetir 2–3 veces solo los casos donde la variación cambie la conclusión. Total estimado ~35–45 agentes de 1–2 min: **avisar y pedir OK antes de lanzar**.
- Registrar además: cuántas búsquedas hasta responder (métrica principal), datos tomados de specs viejos, respuestas con confianza sobre refs.

## Tareas

- [x] Compilar los binarios de variante y renderizar las skills.
- [x] Pedir OK con el número de corridas; correr y calificar contra `context-eval.local.json`.
- [x] `bench/results/contexto-B.csv` (métricas) y detalle `.local`; un ejemplo antes/después con la evidencia que ganó o perdió el agente.

## Aceptación

- Tabla por pregunta y variante: calidad, búsquedas, lecturas, contexto, costo, latencia. Conclusión por hipótesis, con el intercambio explícito si una variante baja tokens pero empeora la corrección, y lo que no se ve en las reservadas.

## Resultado (2026-11-29)

- **Modelo:** Sonnet, no Haiku. El usuario pidió un modelo realista para desarrollo ("comparar con Haiku es injusto"); la base se rehízo con Sonnet. Contexto base calibrado: 50.1k (Haiku: 50.0k). El prompt va en un archivo que el agente lee primero (una llamada fija en todas las variantes, descontada del costo).
- **Corridas:** 36 de desarrollo (9 × base, guía, salida, todo) y 8 reservadas (base y todo). Las 4 de q12/q13 se cortaron por el límite de uso tras 1 llamada; se relanzaron desde cero con otra sesión de unicorn y sus logs se apartaron.
- Métricas en `bench/results/contexto-B.csv`; detalle por pregunta en `bench/context-eval-B.local.md`.

| Variante | Correctas dev | Búsquedas | Costo dev | vs base | Reservadas | Costo res. | vs base |
|---|---|---|---|---|---|---|---|
| base | 8 + 1 parcial | 34 | 2.64M | 100 % | 4/4 | 1.14M | 100 % |
| guía | 8 + 1 parcial | 32 | 2.58M | 98 % | — | — | — |
| salida | 9/9 | 36 | 2.41M | 91 % | — | — | — |
| todo | 8 + 1 parcial | 24 | 2.16M | 82 % | 4/4 | 0.84M | 73 % |

- **H2 (costo dominante = búsquedas exploratorias):** confirmada. "todo" baja de 34 a 24 búsquedas y de 37 a 29 llamadas con el mismo contexto final medio (~62.6k); el ahorro viene de menos vueltas, no de fragmentos más chicos.
- **Guía sola** casi no cambia el costo; **salida sola** mejora la corrección (q07: llega el tope fijo de capas; q05: llegan las dos constantes). Juntas suman el efecto.
- **Ejemplo antes/después (q05, anonimizado):** "¿cuántos floats lleva cada estampa?". Base: 4 búsquedas, responde 20 desde la constante del lado Dart y declara que no pudo ver la del núcleo. Todo: 1 búsqueda con palabras del código (la guía), COVERAGE con ✓ en los 4 términos; el fragmento de la constante del lado Dart llega entero con su comentario y responde 20 con cita. Ninguna de las dos cita la constante del núcleo (salida sí, con 2 búsquedas).
- **Intercambio:** q04 (flujo Dart → Rust) en "todo" costó 56 % menos que en base (5 llamadas contra 11) y es parcial: cita el cruce FFI y la entrada en Rust pero no el armado del búfer en Dart. Base y guía fueron completas. Con una corrida por caso no se puede separar del azar del agente; se registra como riesgo de cortar antes en flujos largos.
- **Specs viejos:** ninguna respuesta tomó un valor de un spec archivado. En q06 y q12 (base) el agente vio el valor viejo y lo marcó como desactualizado frente al código.
- **Sin evidencia (q11, q13):** "no hay evidencia" en todas las variantes. `TRY` apareció en 1 de 2 y no subió las búsquedas (q11: 7 → 3; q13: 4 → 2). **`TRY` se conserva.**
- **Reservadas:** sin regresiones; "todo" −27 % de costo.
- **No cubierto:** repeticiones (una corrida por caso; el límite de uso semanal impidió repetir q04), Opus.

Docs: benchmarks — con Sonnet (base de contexto 50.1k), la variante "todo" baja búsquedas 34 → 24 y el costo −18 % en dev y −27 % en reservadas sin perder corrección; el ahorro viene de menos vueltas, no de fragmentos más chicos. `TRY` se conserva.
