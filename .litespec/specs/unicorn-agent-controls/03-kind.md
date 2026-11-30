# 03 Tipo de fragmento (`--kind`)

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

- [ ] Tabla de grupos (enumerar los kinds reales de `syntax.rs`/`chunk.rs`) y filtro sobre candidatos.
- [ ] CLI y MCP.
- [ ] Tests: `--kind const` sobre un fixture con constantes y funciones solo trae constantes; kind desconocido → error con la lista válida.
- [ ] Medir en A: preguntas de valor (q03, q05, q09) con `--kind const`.
- [ ] README EN/ES y `cli.md`.

## Aceptación

- Se conserva si en A baja tokens o sube decisivas visibles en las preguntas de valor sin perder ninguna.
