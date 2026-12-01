# 00 Línea base y medición de volumen

**Estado:** done (2026-12-01).

**Sin agentes:** este paso es un script local que corre `unicorn` directamente. No gasta cuota y sirve para revisar cada paso del 01 al 05. Las pruebas con agentes van solo al final, en el paso 07.

**Resultado:** un número reproducible del tamaño de la salida de Unicorn por pregunta, sin agentes, para comparar cada paso antes de gastar cuota.

## Contrato

- Script en `bench/` (por ejemplo `bench/volume.py`, de biblioteca estándar):
  - corre sobre `bench/llama.cpp` las consultas que usaron los agentes en v0.1.2, tomadas de los `unicorn.log` de `bench/work/`, o un conjunto fijo derivado de ellas;
  - mide, por consulta: caracteres de salida, líneas de cabecera, fragmentos con contenido y si la línea de la evidencia de `questions.json` queda visible.
- Con el binario actual (v0.1.2) queda la línea base: `bench/v0.1.2/volume.csv`.
- Referencia con agentes: los CSV de `bench/v0.1.2/`, sin corridas nuevas en este paso.

## Tareas

- [x] Extraer y fijar el conjunto de consultas (`bench/volume-queries.json`).
- [x] Escribir el script y guardar la línea base.

## Aceptación

- Dos corridas seguidas dan el mismo CSV, salvo la latencia.
- Para cada pregunta hay al menos una consulta en la que la evidencia queda visible con v0.1.2.

## Hecho

- `bench/volume.py` (`--extract` arma `bench/volume-queries.json`: 62 consultas de 14 preguntas, la primera búsqueda de cada corrida Claude de la variante unicorn, sin flags de presupuesto). Mide caracteres, líneas de cabecera, resultados, con contenido y si la evidencia (±10 líneas) queda visible.
- Línea base: `bench/v0.1.2/volume.csv` (con potion: mediana 4384 caracteres, evidencia en 46/62 consultas y 13/14 preguntas) y `bench/v0.1.2/volume-lexical.csv` (solo léxico, comparable con lo que se puede compilar en esta máquina: mediana 2224, total 171 661, cabecera 5 líneas, evidencia 44/62 y 12/14).
- Desvío: la comparación de la versión nueva es solo léxica (la build con embeddings necesita cmake/libclang, que no hay acá).
