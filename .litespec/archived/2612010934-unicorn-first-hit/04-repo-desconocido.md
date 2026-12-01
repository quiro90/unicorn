# 04 Repo que el modelo no conoce

**Estado:** done (2026-12-01).

**Resultado:** sabemos si Unicorn rinde donde el modelo no tiene un mapa previo y donde grep no puede adivinar nombres. Así se evita ajustar todo a llama.cpp, que el modelo ya conoce.

## Contrato

- **Un segundo corpus, fijado en un commit,** que el modelo probablemente no conozca: un repo público chico o mediano, creado o muy cambiado después del corte de entrenamiento de los modelos, con código de verdad (no un tutorial). **Lo elige el usuario y se descarga con su OK**. Un repo privado como puchiapp queda fuera, porque los datos del bench son públicos.
- **5 o 6 preguntas** con evidencia `path:líneas`, mezclando:
  - nombre exacto;
  - valor por defecto;
  - concepto sin nombre;
  - una sin evidencia.
- **Consultas sin agentes:** las escribe el agente del spec como las escribiría un modelo que no conoce el repo (palabras de la pregunta, sin nombres internos), más las de grep equivalentes.
- Misma métrica que en el paso 00.

## Tareas

- [x] Elegir el repo con el usuario y fijar el commit.
- [x] Preguntas y evidencia en `bench/` (archivo propio, como `questions.json`).
- [x] Consultas de Unicorn y de grep, y línea base.

## Aceptación

- Primer acierto medido en los dos corpus, con el de grep al lado.

## Hecho

- Corpus: el propio Unicorn en `8871e4362d53` (elección del usuario). Se prepara con `git archive` en `bench/work/corpus-unicorn`, fuera de git.
- [`bench/first-hit-unicorn.json`](../../../bench/first-hit-unicorn.json): 10 preguntas (9 con evidencia y 1 sin), con 2 consultas de Unicorn y 1–2 de grep cada una, escritas como por un modelo que no conoce el repo.
- Resultado: Unicorn 7/18 (39 %) → 10/18 (56 %); grep 13/18 (72 %) con mediana de 346 caracteres. **En un repo desconocido grep sigue ganando.** Fallan las preguntas por concepto cuyo valor vive en una constante de poca cobertura (u04) y las que ganan las docs/specs del repo.
- Sesgo: los patrones de grep los escribí conociendo el repo, y algunos usan nombres reales (`fn combine`, `Relevance::High`), lo que favorece a grep.
