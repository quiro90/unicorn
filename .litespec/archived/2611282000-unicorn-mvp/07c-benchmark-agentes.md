# 07c — Benchmark de costo total con agentes (puchiapp)

Estado: done · Prerrequisitos: 07b
Execution: medium | review: imparcialidad entre variantes y calificación contra respuestas verificadas
Owner: principal (diseño, revisión, calificación); subagentes sonnet (tareas y ejecuciones)

## Objetivo

Decidir con datos si Unicorn reduce el costo total por tarea sin perder calidad, y en qué tipo de tarea. El usuario aprobó el diseño (2026-11-28). Este resultado decide los pasos 08–10 y el posible modo "contexto".

## Diseño (fijado antes de ejecutar)

- **Tareas (8)**, en `bench/puchiapp-tasks.local.md`, cada una con su respuesta verificada:
  - 2 por nombre y 2 por concepto (las de 06).
  - 3 de flujo multiarchivo y 1 de orientación (nuevas, verificadas por el principal antes de usarlas).
- **Variantes:**
  - **A:** Grep/Glob/Read.
  - **B:** skill + `unicorn`; Read solo de los rangos que reporta Unicorn.
  - **C:** delegación, con un subagente Explore que responde la pregunta. Costo de C = tokens del Explore + 1 turno extra estimado del agente principal.
  - Ninguna variante lee `.claude/` ni `.agents/`. Todas pueden leer el código y los docs. Modelo sonnet para todas.
- **Métricas:**
  - Llamadas a herramientas (principal).
  - Contexto final (`subagent_tokens`).
  - Costo total estimado: Σ del contexto por turno ≈ (llamadas+1)·base + crecimiento·(llamadas+1)/2, con base = contexto mínimo observado. Es una estimación.
  - Tiempo.
  - Calidad: correcta / parcial / incorrecta según la respuesta verificada, y líneas exactas frente a aproximadas.
- **Criterio de éxito:**
  - En las tareas de flujo y orientación, B < A en costo con calidad ≥, y B ≪ C.
  - En las tareas por nombre y concepto, B ≈ A (±10 %).
  - Si B pierde también en flujo, se replantea el enfoque (modo solo ubicaciones o parar).
  - Las diferencias dentro del ruido se repiten antes de concluir.

## Tareas

- [x] Crear y verificar las 4 tareas nuevas.
- [x] Ejecutar 24 agentes (8 tareas × A/B/C).
- [x] Calificar las respuestas y registrar la tabla y la conclusión.

## Resultados (2026-11-28, sonnet, 1 corrida por tarea)

Datos brutos por tarea (contexto final / llamadas):

| Tarea | A Grep/Read | B Unicorn | C Explore | Calidad A / B / C |
|---|---|---|---|---|
| T1 nombre | 56.8k / 1 | 57.2k / 2 | 40.0k / 2 | ✓ / ✓ / ✓ |
| T2 nombre | 55.9k / 2 | 55.9k / 2 | 40.3k / 2 | ✓ / ✓ / ✓ |
| T3 concepto | 62.6k / 3 | 59.9k / 5 | 43.7k / 5 | ✓ / ✓ / ✓ |
| T4 concepto | 60.2k / 2 | 58.4k / 4 | 44.8k / 3 | ✓ / ✓ (no abrió el delete) / ✓ |
| T5 flujo login | 89.0k / 10 | 65.0k / 4 | 57.9k / 5 | ✓ / ✓ (sin duración del bloqueo) / ✓ (leyó `.env.backend`) |
| T6 flujo ubicación | 73.7k / 11 | 61.8k / 4 | 56.7k / 9 | ✓ / **parcial** (no halló start ni get) / ✓ |
| T7 flujo push | 75.1k / 10 | 63.8k / 7 | 53.1k / 3 | ✓ / **parcial** (no halló register/unregister) / ✓ |
| T8 orientación | 75.5k / 5 | 58.5k / 4 | 47.0k / 5 | ✓ / ✓ / ✓ |

Costo total estimado (Σ contexto por turno ≈ (llamadas+1)·(base+final)/2; base 54k en A/B y 38k en Explore; C suma 2 turnos del agente principal ≈ 110k):

| Tipo | A | B | C | B frente a A | B frente a C |
|---|---|---|---|---|---|
| nombre + concepto (T1–T4) | 680k | 954k | 1086k | **+40 %** | −12 % |
| flujo + orientación (T5–T8) | 2651k | 1339k | 1638k | **−49 %** | −18 % |

Crecimiento del contexto principal en las tareas de flujo (lo que el agente arrastra al resto de la sesión): A ~+24k, B ~+8k, C ~+1-2k (solo el informe).

Criterio fijado:
- Flujo: B < A en costo ✓ (−49 %), pero calidad ≥ A ✗ (2 de 4 parciales).
- B ≪ C ✗ (−18 %).
- Nombre/concepto: B ≈ A ±10 % ✗ (+40 %, por más llamadas: T3 5 frente a 3 y T4 4 frente a 2).

Conclusión:
- Unicorn sirve donde se pensó: en tareas de flujo reduce el costo a la mitad frente a Grep/Read y deja el contexto principal mucho más limpio.
- Pero B se detiene antes de cubrir todo el flujo: le faltan piezas hermanas (Start/Get de location, Register/Unregister de devices). Es un problema de recall y de expansión, no de presupuesto.
- En búsquedas puntuales no aporta (+40 %).
- La delegación (C) da la mejor calidad con un costo intermedio, pero lee archivos sensibles (`.env.backend`), que Unicorn excluye.
- Con 1 corrida por tarea, las diferencias de ±10 % son ruido. Las de −49 % y +40 % no lo son.

Implicaciones para el plan:
1. **Modo "contexto"/expansión (prioridad):** al encontrar un símbolo, incluir sus hermanos (mismo archivo de rutas, mismo prefijo de servicio, `Start/Update/Get/Stop*`) y sus llamadores/llamados como refs baratas. Ataca directamente los parciales de T6/T7.
2. **Skill:** indicar cuándo no usar Unicorn (nombre exacto conocido → Grep/Read). Recomendar Unicorn para flujos, conceptos y orientación, y una segunda búsqueda dirigida antes de concluir un flujo.
3. Índice y embeddings siguen en espera; el cuello de botella observado es la cobertura del flujo, no la velocidad.
Executed: principal (diseño, calificación) + 27 subagentes; corrections: 0
Docs: benchmark — Unicorn −49 % de costo en tareas de flujo frente a Grep/Read, pero con 2/4 respuestas parciales; +40 % en búsquedas puntuales; la delegación a Explore da la mejor calidad, a un costo intermedio.
