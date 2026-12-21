# 00 Línea base

**Estado:** done (2026-12-01). Resultado en [bench/v0.2.1](../../../bench/v0.2.1/README.md).

**Resultado:** antes de tocar nada, sabemos cuánto acierta y cuánto devuelve la versión actual, con consultas que no favorecen a nadie. Así el paso 08 compara contra algo fijo.

## Contrato

- **Binario de referencia:** se copia el `unicorn` actual (v0.1.3 de desarrollo, `unicorn-first-hit`) a `bench/work/` con su hash, fuera de git, para poder repetir la línea base después de la limpieza.
- **Las mediciones actuales se reutilizan:** primer acierto en llama.cpp (`bench/v0.1.3/first-hit-final.csv`) y en el repo desconocido (`unicorn-first-hit-final.csv`, `unicorn-grep.csv`).
- **Consultas sin sesgo para el repo desconocido:** las escribe un modelo que no conoce el repo y solo recibe la pregunta (por ejemplo Haiku por API o un subagente sin acceso al código). Pide dos versiones por pregunta:
  - la que escribiría para `rg`/`grep` (patrón y flags);
  - la misma con `--words`, para la versión nueva.
  Se guardan en `bench/first-hit-unicorn.json` (campo nuevo, sin pisar las consultas actuales).
- **Línea base con esas consultas:** grep (rg real) y Unicorn actual, con `bench/volume.py`.
- **Web:** el costo y los caracteres de w01–w03 con Sonnet ya están en `bench/v0.1.3/first-hit-sonnet.csv`; no se repite.

## Tareas

- [x] Guardar el binario de referencia y su hash.
- [x] Generar las consultas sin sesgo (con OK del usuario si gasta cuota).
- [x] Medir grep y Unicorn actual con ellas.
- [x] Anotar la línea base en `bench/v0.2.1/README.md`.

## Aceptación

- Hay una tabla de primer acierto y caracteres por consulta, grep contra Unicorn actual, en los dos corpus.
