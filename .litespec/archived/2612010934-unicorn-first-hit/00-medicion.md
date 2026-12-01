# 00 Medición previa

**Estado:** done (2026-12-01).

**Resultado:** una línea base sin agentes que dice, por consulta, si Unicorn y grep ponen la evidencia en la primera respuesta, en qué posición y con cuántos caracteres.

## Qué se mide

- **Unicorn:** ampliar `bench/volume.py` con:
  - la posición de la evidencia (1, 2, 3 o más; 0 si no aparece);
  - el primer acierto (posición 1 a 3);
  - si está dentro del contenido o solo en las líneas coincidentes.
- **grep con los mismos patrones:** extraer de los transcripts de v0.1.2 (`bench/work/*-native-*`) la primera búsqueda nativa de cada corrida (Grep/`rg`/`grep`), reproducirla con `rg` sobre `bench/llama.cpp` y medir caracteres y si la línea de la evidencia aparece. Las consultas van a `bench/grep-queries.json`.
- **Resumen por pregunta**, con las dos herramientas lado a lado: primer acierto, mediana de caracteres y evidencia por cada 1.000 caracteres.
- **Lista de fallas con su causa**, como la tabla de hallazgos del spec, completa.

## Tareas

- [x] Ampliar `volume.py` (posición y primer acierto).
- [x] Extraer y reproducir las búsquedas nativas (`--grep`).
- [x] Línea base en `bench/v0.1.3/first-hit.csv` y `grep.csv`, con un resumen corto en `bench-dev/`.

## Aceptación

- Dos corridas seguidas dan el mismo CSV.
- Cada falla de Unicorn tiene una causa anotada.

## Hecho

- `bench/volume.py` mide la posición (`rank`) y el primer acierto (`first_hit`, top 3). Con `--extract-grep`/`--grep` reproduce con `rg` el primer Grep de cada corrida native de Claude en v0.1.2 (72 llamadas, `bench/grep-queries.json`; si no hay `rg` en el PATH, usa el que trae `claude`, el mismo motor que su Grep). Con `--suite` mide otro corpus.
- Línea base en llama.cpp: Unicorn 41/58 (71 %), mediana 936 caracteres; grep 65/68 (96 %) en cualquier parte de su salida, mediana 654. Reproducible (dos corridas dan el mismo CSV).
- Causas de las fallas: la definición sin nombre o detrás de los usos (q01, q02, q10); filtros equivocados (q04, q05); palabras junto con `--regex` que daban error (q01); un término compuesto dentro de un identificador más largo (q14).
- Fricción encontrada de paso: `unicorn search a b`, sin comillas, daba error.
- Corrección: una primera versión del script subestimaba grep (rutas `./` y archivos sin nombre en la salida); los números de arriba ya están corregidos.
