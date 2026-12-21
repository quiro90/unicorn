# 03 Tipo de fragmento (`--kind`)

**Estado:** done (2026-11-30).

**Resultado:** la IA pide solo definiciones de cierto tipo (funciones, tipos, constantes, secciones de docs), por ejemplo para fijar un valor sin traer cuerpos de funciones.

- `--kind fn|type|const|doc|text` (repetible o con coma). Grupos estables sobre los `kind` reales, que dependen del lenguaje:
  - `fn`: `fn`, `function`, `method`, `getter`, `setter`, `operator`, `constructor` (`syntax.rs`);
  - `type`: clase, struct, enum, trait, interface, mixin, extension, impl (listar los que emite `syntax.rs`);
  - `const`: `const` (`chunk.rs`, `constant_chunks`);
  - `doc`: `section`, `header` (Markdown);
  - `text`: fragmentos de ventana sin kind.
- Se aplica sobre los candidatos rankeados, antes de armar el contexto (`context.rs`/`retrieve.rs`), así no consume huecos de `max_fragments`.
- `FILTER` muestra `kind: const`.

## Tareas

- [x] Tabla de grupos (enumerar los kinds reales de `syntax.rs`/`chunk.rs`) y filtro sobre candidatos.
- [x] CLI y MCP.
- [x] Tests: `--kind const` sobre un fixture con constantes y funciones solo trae constantes; kind desconocido → error con la lista válida.
- [x] Medir en A: preguntas de valor (q03, q05, q09) con `--kind const`.
- [x] README EN/ES y `cli.md`.

## Aceptación

- Se conserva si en A baja tokens o sube decisivas visibles en las preguntas de valor sin perder ninguna.

## Implementado

- `scope.rs`: `KindGroup`, `Kinds`. Grupos: `fn` (fn, function, func, def, method, getter, setter, operator, constructor, property, macro), `type` (class, struct, enum, trait, interface, mixin, extension, impl, record, union, type, mod, delegate), `const` (const, let, var y el `header` de código, donde viven las constantes de nivel superior), `doc` (section y el `header` de docs), `text` (sin kind). Filtro en `apply_scope`.
- **Alternativa agregada tras la primera medición:** con `--kind const` la búsqueda de texto arma también `chunk.rs::constant_chunks_at_hits`, un fragmento por bloque de constantes que contiene una línea que coincide, cualificado con su dueño (`Limits.maxFps`). `constant_chunks` se refactorizó en `const_block`/`constants`/`const_chunk`. Sin esto, q09 natural perdía la decisiva: las `static const` de Dart quedan dentro del fragmento `class`.
- CLI `--kind`, MCP `kind` (enum). `FILTER: kind: const` (sin conteo de archivos si no hay filtros de ruta); JSON `filters.kind`.

## Verificación

- `scope.rs::kind_tests`, `search.rs`: `--kind const` en un fixture con constante, función y struct solo trae `const`/`header`; kind desconocido → error con `fn, type, const, doc, text`. Suite completa, fmt y clippy (también `--no-default-features`) en verde; A-base sin flags idéntica a la base.
- A-controles (`s03`), `--kind const` frente a la misma consulta sin flag:
  - q03 natural: absent|absent ~1490 → visible|visible ~203; code: absent ~1499 → absent ~133.
  - q05 natural: absent ~1441 → visible ~1488; code: visible ~1480 → visible ~1431.
  - q09 natural: visible ~1493 → visible ~143; code: absent ~1477 → visible ~145.
- **Decisión:** se conserva (sube decisivas y baja tokens, sin perder ninguna).

Docs: cli.md (`--kind`, grupos, `constant_chunks_at_hits`); README EN/ES.
