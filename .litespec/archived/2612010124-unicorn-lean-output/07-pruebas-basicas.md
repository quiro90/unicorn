# 07 Pruebas básicas con un modelo

**Estado:** done (2026-12-01).

**Acuerdo (usuario, 2026-11-30):** "pruebas básicas solo al final… este spec quiero que sean mejoras y mediciones básicas mínimas con sonnet o opus (da igual)". La medición general de modelos la hace el usuario después, con la versión ya generada, y no forma parte de este spec.

**Resultado:** un control mínimo de que las mejoras bajan el costo sin perder aciertos, antes de cerrar el spec.

## Contrato

- **Una sola corrida** con Claude Code y un modelo, Sonnet u Opus. Corren las 17 preguntas, en las variantes mixed y unicorn. Native se toma de `bench/v0.1.2/` con el mismo modelo; se vuelve a correr solo si cambió la versión del agente.
- **Se compara con v0.1.2:** caracteres por llamada, costo, tiempo, llamadas y aciertos.
- **Strikes débiles:** se fija 3 o 4 según lo que se vea en estas corridas.
- **Datos de desarrollo:**
  - se guardan en `bench/v<versión>/`, con un README que avisa que no son definitivos;
  - el resumen va en `.litespec/docs/bench-dev/v<versión>.md` y también registra lo que no mejoró;
  - nada va a los README.
- **Fuera de este paso:** otros modelos y agentes, y más de una corrida.

## Tareas

- [x] Corrida: la lanza el usuario o, con su OK, el agente, porque gasta cuota. Después se califica con `grade.py`.
- [x] Comparar con v0.1.2.
- [x] Escribir el resumen en `bench-dev/` y poner el estado final del spec.

## Aceptación

- La aceptación global del spec, con números.

## Hecho

- Volumen sin agentes (léxico, 62 consultas): mediana 2224 → 936 caracteres, cabecera 5 → 2 líneas, la misma evidencia visible (44/62 y 12/14).
- Sonnet, mixed y unicorn, 1 corrida ([`bench/v0.1.3/`](../../../bench/v0.1.3/README.md), [resumen](../../docs/bench-dev/v0.1.3.md)):
  - acierto igual que en v0.1.2;
  - la web en la variante unicorn ya funciona;
  - unos 1000–1100 caracteres por llamada, contra unos 2000;
  - mediana de costo $0,018–0,020, contra $0,024–0,029, con cautela: la primera corrida dio unos $0,030 por la caché del prompt.
- La primera corrida encontró dos `EMPTY` falsos (memoria de búsqueda y `-w` con `\(`), que se arreglaron (pasos 02 y 03) y se volvió a correr.
- Regla de débiles: quedó en 3 (`WEAK` tres veces y concluir).
