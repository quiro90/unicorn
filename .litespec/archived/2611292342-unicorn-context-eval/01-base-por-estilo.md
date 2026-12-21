# 01 Línea base A por estilo de consulta

**Resultado:** para cada pregunta se sabe qué estilo de consulta encuentra la evidencia decisiva con el Unicorn actual: frase natural, palabras de código o regex. Es la referencia de A para los pasos 02–07 y alimenta la guía (02).

- Consultas en `bench/context-eval.local.json`: hoy cada pregunta tiene una `query` (frase natural). Nuevo: `styles: {natural, code, regex}`, escritos sin mirar la salida de Unicorn (lo que escribiría alguien que conoce el vocabulario del repo, no la respuesta). Las reservadas (q06, q08, q12, q13) también, pero se informan aparte.
- `bench/visible.py`: nuevo `--style natural|code|regex|all` (regex agrega `--mode regex`). Por estilo: rango decisivo `visible|cut|ref|absent`, tokens de salida y términos ✓ no visibles. También informa las **líneas entregadas por línea decisiva visible** (eficiencia del extracto, para 05).
- Estado: binario `unicorn-base.exe`, índice y home fijos del protocolo (spec.md).

## Tareas

- [x] Escribir los tres estilos de las 13 preguntas.
- [x] Extender `visible.py` con `--style` y la métrica de líneas por decisiva.
- [x] Correr la base por estilo y guardar `bench/results/contexto-A.csv` (solo ids y métricas) y el detalle en `.local`.

## Aceptación

- Tabla pregunta × estilo con el estado de cada decisiva y los tokens; se repite igual en dos corridas (`--fresh`, índice fijo).
- Checks: ninguno de Rust (no toca Unicorn); `python -I -X utf8 bench/visible.py … --style all` corre sin errores.

## Evidencia (2026-11-29)

- `visible.py` ahora mide sobre el render compact (sirve con extractos) y absorbió `logstats.py` (subcomando `logs`); `run --style all` corrió dos veces con CSV idéntico.
- Decisivas visibles en la base: natural 2/19, código 4/19, **regex 12/19**. Tokens medios ~1181 / ~937 / ~1040. ✓ no visibles: 10 / 5 / 0.
- La regex acierta pero entrega fragmentos enteros: 48 líneas por decisiva en q02, 109 en q12.
- Los estilos `code` y `regex` se escribieron con conocimiento del repo: son una cota superior de lo que un agente escribe al conocer el vocabulario.
- Resultado: `bench/results/contexto-A.csv` (variante `base`).

Docs: benchmarks — con el motor léxico, la regex con el nombre probable encuentra la evidencia decisiva mucho más que las frases (12/19 frente a 2/19), pero entrega fragmentos enteros.
