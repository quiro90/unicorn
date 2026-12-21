# 02 Filtros que dejan afuera la evidencia

**Estado:** done (2026-12-01).

**Resultado:** cuando el agente filtra mal (`--include sampling.h` y el valor está en otro archivo), Unicorn lo dice en una línea y el agente no gasta otra ronda adivinando.

## Contrato

- Si con los filtros (`--path`, `--include`, `--exclude`, `--kind`) el resultado es `weak` o `empty`, pero sin ellos hay coincidencias fuertes, se agrega una línea con la mejor:

  `OUTSIDE FILTER: 12 strong hits, best common/common.h:142 → drop --include`

- Cuesta una búsqueda extra sin filtros, solo en ese caso. Esa búsqueda queda con su propio plazo y, si no llega, se omite.
- Nunca reemplaza el resultado: el agente decide.

## Tareas

- [x] Búsqueda sin filtros como respaldo (`main.rs` o `retrieve.rs`), con su plazo.
- [x] Línea en compact y campo en JSON (`outside_filter`).
- [x] Test en el fixture.
- [x] Medir q04, q05 y q09.

## Aceptación

- En las consultas con filtro equivocado del paso 00, la línea nombra el archivo de la evidencia.

## Hecho

- `main.rs::outside_filters`: si con filtros sale `weak`/`empty`, se repite la búsqueda sin `--path`/`--include`/`--exclude`/`--kind`, y si hay resultados `high` se agrega `NOTE: outside the filters: N strong hits, best path:a-b → drop --include`. No aplica a `refs` (filtra a propósito) ni con fuentes web/MCP.
- Los avisos que empiezan con `NOTE:` se imprimen en la salida compacta. Antes solo salían en JSON, también el de la memoria ("same search again").
- Desvío: va en `warnings` (JSON) y no en un campo `outside_filter` propio.
- Fricción de la CLI, arreglada acá: palabras sin comillas se juntan en una consulta, y palabras con `--regex` usan el regex con `NOTE: words ignored with --regex: …` en lugar de un error. q01 llegó a 3/3 (88 %).
- q04 y q05 con el filtro equivocado ahora nombran el archivo bueno (`common/common.h:231-307`, `conversion/base.py`). La métrica no lo cuenta, porque es una línea y no un resultado.
