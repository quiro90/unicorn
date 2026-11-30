# 02 Alcance por tipo de archivo (`--only`)

**Resultado:** la IA restringe la búsqueda a código, docs, tests o config con una palabra, sin listar comodines.

- `--only code|docs|tests|config` (repetible o con coma). Es azúcar sobre los globs del paso 01: se traduce a `--include`/`--exclude` y aparece expandido en `FILTER`, así la IA ve exactamente qué se aplicó.
- Grupos fijos y documentados (nuevo, `walk.rs` o un módulo `scope.rs`), por extensión y ubicación:
  - `code`: extensiones de código fuente (las que fragmenta tree-sitter más las comunes: `.rs`, `.dart`, `.cs`, `.ts`, `.js`, `.py`, `.go`, `.kt`, `.swift`, `.c`, `.cpp`, `.h`, `.wgsl`…), tests incluidos; nunca docs ni config. Para código sin tests: `--only code --exclude` con los globs de `tests`, o `--only code,-tests` (decidir al implementar; asunción: la forma con `-` es más corta para la IA).
  - `docs`: `*.md`, `*.mdx`, `*.rst`, `*.txt`, `*.adoc`.
  - `tests`: `test/`, `tests/`, `*_test.*`, `*.test.*`, `*_spec.*`, `spec/` (los mismos que hoy penalizan el score como test; reutilizar esa lista).
  - `config`: `*.toml`, `*.yaml`, `*.yml`, `*.json`, `*.ini`, `pubspec.*`, `Cargo.*`, `*.csproj`.
- No es una regla interna de relevancia: solo un atajo explícito que la IA pide.

## Tareas

- [ ] Grupos y traducción a globs; combinación con `--include`/`--exclude`.
- [ ] CLI y MCP (`only` como enum).
- [ ] Tests: `--only docs` solo trae `.md`; `--only code` no trae `.md`; `FILTER` muestra la expansión.
- [ ] Medir en A: preguntas de "cómo funciona hoy" con `--only code` frente a `--exclude "*.md"`.
- [ ] README EN/ES y `cli.md`.

## Aceptación

- `--only code` equivale en resultados a su expansión escrita a mano.
- Se conserva solo si en A es al menos tan bueno como `--exclude "*.md"`; si no aporta frente a eso, se descarta y se registra por qué.
