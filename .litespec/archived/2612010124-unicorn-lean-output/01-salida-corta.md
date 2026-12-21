# 01 Salida corta por defecto

**Estado:** done (2026-12-01).

**Resultado:** sin flags, `search` devuelve una lista ordenada y precisa, parecida a grep pero con ranking. Para ver más se usa `read`.

## Contrato (a ajustar con la medición del paso 00)

- **Cada resultado ocupa una línea:** `[n] path:línea Símbolo (kind) high|medium`, más la línea que coincide (o las 1 a 3 líneas más cercanas al match), no el cuerpo del fragmento.
- **Cantidad:** hasta 8 resultados. Solo el primero lleva cuerpo, recortado alrededor del match a unas 15 a 20 líneas, y solo cuando su puntaje es `high` y le saca distancia al segundo.
- **Presupuesto:** unos 2.000 caracteres (hoy 6.000). `--detail fragments|full` y `--max-chars` siguen para quien pida más.
- **Cabecera mínima:**
  - siempre: `STATUS` y `FRAGMENTS`;
  - `FILTER` solo si hay filtros;
  - `COVERAGE` solo si algún término no quedó cubierto (`✗` o solo `ref`);
  - `TRY` solo si hay vacíos o términos sin cubrir;
  - `ROUTE` y `QUERY`, solo en JSON o con `--detail full`.
- **`read` como siguiente paso natural:** cada resultado trae la ubicación lista para `unicorn read path:a-b`.

## Tareas

- [x] Nuevo `Detail` por defecto (nombre a decidir: `auto` cambia de significado o se crea `locate`) en `model.rs` y `context.rs`, y en el render compact.
- [x] Recorte alrededor del match para el primer resultado.
- [x] Cabecera condicional (`render.rs`) y JSON (si cambia un campo, `schema_version` 6).
- [x] MCP con el mismo default.
- [x] Tests: cabecera mínima, una línea por resultado y cuerpo solo en el primero.
- [x] `cli.md`, README EN/ES (flags y defaults, sin números del bench).

## Aceptación

- Medición del paso 00: los caracteres por consulta bajan al menos un 50 %, y la línea de la evidencia sigue visible (en el resultado o en su `path:línea`) en las mismas preguntas que con v0.1.2.
- `--detail fragments` da la salida de antes.

## Hecho

- `Detail::Locate`, default en CLI y MCP (la biblioteca sigue con `Auto`): una línea por resultado con hasta 2 líneas coincidentes (`n: texto`, `hits` en JSON); solo el primero lleva contenido, si es `high`, a lo sumo 20 líneas y la mitad del presupuesto (extracto alrededor de las coincidencias; si no entra, queda como ref con líneas). 2000 caracteres por defecto (`LOCATE_MAX_CHARS`).
- Cabecera mínima (`render_lean`) salvo `--detail full`; `MORE: n →…` en lugar de `OMITTED` al ubicar. `schema_version` 6.
- Tests nuevos en `tests/search.rs` y ajustes en `context.rs`; `cli.md` y README EN/ES actualizados.
- Volumen léxico (62 consultas): mediana 2224 → 936 caracteres (−58 %), total 171 661 → 68 577 (−60 %), cabecera 5 → 2 líneas, sin perder evidencia (44/62 y 12/14 en ambas).
