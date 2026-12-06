# 04 · Notas, validación, interés y limpieza

**Qué es.** Qué recibe el modelo, qué devuelve, cómo lo controla Unicorn y cómo decide qué se queda y qué se olvida.

## Entrada y salida del modelo

- **Entrada:** el prompt del paso 00 y la conversación del bloque, con cada mensaje como `user: …` o `ai: …`. Las respuestas largas de la IA van acortadas con `distill`. Sin ids, sin fechas y sin temas guardados: el modelo solo tiene que entender de qué se habló.
- **Salida:** Markdown con un `#` por tema, una línea por idea con su estado (decidido, propuesto, hecho, descartado o pendiente) y `Tags:` al final. Si no hay nada que guardar, responde `nothing`.

## Control (Unicorn, antes de guardar)

- [x] Lo que va entre comillas invertidas tiene que estar en la conversación, sin importar mayúsculas ni puntuación. Lo que no aparece queda anotado en la nota como «sin respaldo» y `recall` lo marca.
- [x] Se descartan los ecos de la plantilla (`# <topic>`, `- <idea>`, tags entre `<…>`) y los títulos escritos como hashtag (`# #Título`).
- [x] **Topes:** 200 caracteres por título, 400 por línea, 30 líneas y 12 tags por nota. Lo que sobra se corta.
- [x] **Fuente:** cada nota guarda agente, sesión, fecha y hora del primer mensaje del bloque, y su offset.

## Interés (persistencia)

Cada tema acumula interés por eventos. Pesan según cuánto se trabajó el tema:

| Evento | Peso | Cuándo |
|---|---|---|
| Trabajado | 3 | una nota nueva reemplaza líneas del tema |
| Ampliado | 2 | una nota nueva se suma al tema o lo crea |
| Traído y usado | 1,5 | un `recall` lo mostró y en los 30 minutos siguientes un bloque del mismo proyecto lo amplía |
| Traído | 0,3 | `recall` lo mostró y no pasó nada más |
| Línea automática al iniciar sesión | 0 | la mostró Unicorn sin que nadie la pidiera |

- [x] **Tope por sesión:** cada tipo de evento cuenta una vez por tema y sesión.
- [x] **Decaimiento por actividad, no por calendario:** cada evento vale `peso × 0,5^(bloques del proyecto desde el evento / 200)`. Un proyecto quieto no olvida nada.
- [x] **Piso por importancia:** un tema con alguna línea vigente que dice «decidido» o «pendiente» (en cualquiera de los idiomas comunes) tiene un piso de interés; uno sin eso no tiene piso.
- [x] `recall` anota «traído» en un registro de solo agregar (`sessions-events.jsonl`), y la próxima corrida lo integra. En caliente no se escribe la base.

## Limpieza

- [x] Al pasar el 90 % de `budget_mb`, se borra hasta el 75 % en este orden:
  1. líneas reemplazadas;
  2. temas de menor interés sin piso;
  3. el resto por interés.

  Después, `incremental_vacuum`.
- [x] Borrado manual (Manager, paso 06): nota, tema, proyecto o todo.

## Pruebas

- Respuestas falsas del modelo: fragmento sin respaldo, ecos de la plantilla, `nothing` y topes.
- Una línea reemplazada queda marcada.
- Pesos y tope por sesión.
- Decaimiento solo con actividad.
- Piso.
- Limpieza en un tope chico de prueba, en el orden indicado.

**Aceptación.** Ningún eco de plantilla llega a la base. Un tema con una decisión vigente sobrevive a una limpieza que borra temas sin piso. Recuperar un tema muchas veces sin usarlo no lo pone por encima de uno trabajado una vez.
