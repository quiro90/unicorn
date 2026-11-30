# 12 `read`: ubicación, búsqueda y tope

**Estado:** done (2026-11-30).

**Acuerdo (usuario, 2026-11-30):** darle a la IA una forma fácil de traer "justo esto" de un archivo grande sin adivinar límites: líneas exactas, aproximadas (la función que contiene una línea), por nombre, por consulta o todo. Reglas claras sobre qué se combina. No se usan reglas de texto ("hasta la próxima llave"): el límite lo pone la estructura que Unicorn ya conoce (`syntax::outline`, secciones Markdown de `chunk.rs`).

**Resultado:** el flujo es `search` encuentra → `read` trae justo eso; la referencia de `search` (`a.rs:140-162`) se copia tal cual.

## Hallazgo (2026-11-30)

- `read` (`ReadArgs`, `fn read`, `main.rs`) acepta archivo, URL/`web:` o `mcp:servidor:id`; flags `--query` (secciones relevantes) y `--max-tokens`. No tiene modos ni rangos: `read walk.rs:152-160` da "no es un archivo legible".
- La skill hoy dice "read that range only if needed" sobre las refs, pero `read` no acepta rangos: la IA usa su propio Read.
- MCP: la herramienta `read` solo aparece si hay fuentes externas (`mcp.rs`).

## Contrato (tres capas)

**1. Ubicación** (como máximo una, pegada a la referencia):

| Escribís | Trae |
|---|---|
| `archivo` | el archivo (o, con búsqueda, sus secciones relevantes) |
| `archivo:150` | la función, clase o sección completa que contiene la línea 150; si no hay ninguna, ±20 líneas (como `near.rs`) |
| `archivo:100-115` | esas líneas exactas |
| `archivo#nombre` | la definición de ese símbolo, o la sección Markdown con ese título; si hay varias, todas (con su línea) |
| URL, `web:`, `mcp:` | la página o el recurso |

**2. Búsqueda** (opcional): `--query "palabras"` **o** `--regex "patrón"` (no los dos), más `--must` / `--not` (combinables) y `--mode semantic|hybrid` si hay motor. Recortan **dentro** de la ubicación y dejan solo las secciones que cumplen. Con `:línea` o `:a-b` dan error claro ("el rango ya es exacto").

**3. Tope** (opcional): `--max-chars N`. Si corta, `NEXT: archivo:línea` para seguir desde ahí.

- En Windows, `C:\x\a.rs:150` se interpreta con la última `:` seguida de dígitos; una ruta que existe tal cual gana (asunción: no hay archivos con `:` en el nombre en Windows).
- MCP: `read` siempre disponible (no solo con fuentes), con `ref`, `query`, `regex`, `must`, `not`, `max_chars`.

## Tareas

- [x] Parseo de `:N`, `:a-b`, `#nombre` en `Target::parse`.
- [x] Recorte por estructura (`syntax::outline` / secciones de `chunk.rs`); `#nombre` por símbolo o título.
- [x] `--regex`, `--must`, `--not` en `read`; validaciones de combinación (`--mode` no: ver Implementado).
- [x] `NEXT:` al cortar; `--max-chars` (paso 13).
- [x] MCP: `read` siempre; parámetros nuevos.
- [x] Tests: cada fila de la tabla; `:150 --query x` da error; `--query` y `--regex` juntos dan error; `NEXT:` al cortar.
- [x] `cli.md`, README EN/ES.

## Aceptación

- `read crates/unicorn-core/src/walk.rs:160` trae `normalize_pattern` entera (152-175) y nada más.
- `read walk.rs#normalize_pattern` trae lo mismo.
- `read walk.rs:152-160` trae 9 líneas.
- `read walk.rs --regex "fn \w+_pattern"` trae las funciones que coinciden.
- Medición (paso 15): para las preguntas donde B leía rangos con el Read del agente, tokens leídos con `read` frente a sin él.

## Implementado

- `sources/read.rs`:
  - `Target::File(path, Option<Locate>)`: `parse_file` toma `:N`, `:a-b` y `#nombre`. Una ruta que existe tal cual gana.
  - `ReadOptions {at, query, regex, must, not, max_chars}`; `Read::new` devuelve `Result`.
  - `located`, `enclosing`, `named`, `headings`, `next_line`.
- **Ajuste medido:** con una línea del cuerpo de un contenedor de más de 40 líneas que tiene miembros (un campo o una constante de clase), `:N` entrega su bloque de constantes (`constant_chunks_at_hits`, como `--kind const`) o ±20 líneas dentro del contenedor, no la clase entera. Sin esto, `autosave.dart:63` y `device_budget.dart:138` daban unos 6000 caracteres (la clase); con esto, 398 y 353.
- `--must`/`--not` en `read` comparan por subcadena sin distinguir mayúsculas. No se agregó `--mode`, porque `read` no usa el motor semántico.
- MCP: `read` siempre disponible, con `regex`, `must` y `not`. Nombra web/MCP solo si hay fuentes (`READ_SOURCES`).
- Tests en `tests/read.rs`:
  - `a_location_brings_exactly_that_part`
  - `a_markdown_heading_and_the_cap_say_where_to_continue`
  - `an_exact_location_takes_no_search`
  - `a_line_in_a_big_class_body_brings_its_constant_block_not_the_class`

## Verificación

- fmt, clippy (también `--no-default-features`), `cargo test --workspace` (todo en verde) y `go vet`/`go test` en `installer/`.
- A-read (privado; 14 decisivas de dev, `read ruta:línea` frente al archivo entero, tokens estimados chars/4):
  - en código, 89–502 tokens frente a 1821–85237 del archivo;
  - `ruta:a-b`, 51–133;
  - todas visibles;
  - en Markdown, `:N` trae la sección entera: en archivos chicos (AGENTS.md, Visión y alcance) cuesta lo mismo que leerlos o un poco más, por la cabecera y los números de línea.

Docs: cli — `read` con ubicación (`:N` definición/sección/bloque de constantes, `:a-b`, `#nombre`), búsqueda (`--query` o `--regex`, `--must`/`--not`, no con rango exacto) y `NEXT:`.
