# 05 · `recall`, línea de inicio y skill

**Qué es.** La única parte en caliente: sin LLM, con Blink y el motor de Unicorn, y solo lectura de `sessions.db`.

## `unicorn recall "consulta"`

- [x] Busca en los temas del proyecto actual con Blink y léxico sobre título, tags y líneas vigentes. Muestra los mejores (hasta 3) que pasan un umbral. Sin resultados: una línea `no session memory for this` y nada más.
- [x] Por tema, las **líneas vigentes**, de la nota más nueva a la más vieja, cada nota con su fecha. Formato de sugerencia, nunca de verdad:

```
topic: Memoria de sesiones · 2026-12-05 · 4 notes · tags: llama.cpp, gemma
  2026-12-05 · Se eligió `Gemma 4 E4B` en `Q5_K_M` como único modelo.
  2026-12-05 · Queda pendiente el paso 04.
  2026-12-04 · Se descartó LFM3 por licencia.
```

- [x] Las líneas reemplazadas salen solo con `--history`, marcadas `(replaced)`. Lo que no tiene respaldo sale con `(unverified)`.
- [x] Tope de ~600 tokens. Los textos van en el idioma original y las etiquetas en inglés.
- [x] `--project RUTA` busca en otro proyecto y `--all` en todos.
- [x] Con la memoria apagada: `session memory is off`.
- [x] Registra el evento «traído» (paso 04) en el registro de solo agregar.

## Línea al iniciar sesión

- [x] El hook, en la guía de inicio, agrega como mucho **una línea**: `-- session memory: open items in "X", "Y"; run unicorn recall "<topic>"`.
  - Lleva los títulos de hasta 3 temas del proyecto con líneas vigentes pendientes, sin contenido.
  - Sin pendientes, no sale nada.
  - No suma interés.
- [x] Lectura con espera de 20 ms; si la base falta o está ocupada, no hay línea.

## Skill

- [x] Una línea en `skills/unicorn/SKILL.md`: cuando la persona habla de sesiones o decisiones anteriores, usar `unicorn recall "<tema>"` y tratar lo que devuelve como pista a verificar. Respeta el tope de 450 tokens (hay test).

## Pruebas

- Líneas vigentes sin las reemplazadas, y `--history`.
- Umbral sin resultados.
- Tope de tokens.
- Línea de inicio solo con pendientes.
- Base ausente u ocupada, sin error.
- Skill bajo el tope.

**Aceptación.** `recall` responde en menos de 100 ms con Blink cargado. Con la memoria apagada, `recall` dice que está apagada y la guía de inicio es idéntica a la actual.
