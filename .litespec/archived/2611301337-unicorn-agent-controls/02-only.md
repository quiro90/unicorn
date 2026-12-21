# 02 Alcance por tipo de archivo (`--only`)

**Estado:** done (2026-11-30); **se revierte en [09](09-include.md)**: decisión del usuario del 2026-11-30, "tipos preseteados sin que la IA sepa qué abarcan traen más dudas que solución". `--only` se saca y su lugar lo toma `--include`.

**Resultado:** la IA restringe la búsqueda a código, docs, tests o config con una palabra, sin listar comodines.

- `--only code|docs|tests|config` (repetible o con coma). `code`, `docs` y `config` se traducen a globs del paso 01 y aparecen expandidos en `FILTER`. **`tests` es por fragmento** (acuerdo 2026-11-30): usa la detección actual (`is_test_path`, `retrieve.rs:804`, y `test_from` para `#[cfg(test)]`, `retrieve.rs:709`), así entran los tests inline de Rust. `FILTER` lo dice (`only: tests (ruta + bloques de test)`).
- Grupos fijos y documentados (nuevo, `walk.rs` o un módulo `scope.rs`), por extensión y ubicación:
  - `code`: extensiones de código fuente (las que fragmenta tree-sitter más las comunes: `.rs`, `.dart`, `.cs`, `.ts`, `.js`, `.py`, `.go`, `.kt`, `.swift`, `.c`, `.cpp`, `.h`, `.wgsl`…), tests incluidos; nunca docs ni config. Para código sin tests: `--only code --exclude` con los globs de `tests`, o `--only code,-tests`. La forma con `-` quita los fragmentos de test, también los inline (asunción: es la más corta para la IA).
  - `docs`: `*.md`, `*.mdx`, `*.rst`, `*.txt`, `*.adoc`.
  - `tests`: `test/`, `tests/`, `*_test.*`, `*.test.*`, `*_spec.*`, `spec/` (los mismos que hoy penalizan el score como test; reutilizar esa lista).
  - `config`: `*.toml`, `*.yaml`, `*.yml`, `*.json`, `*.ini`, `pubspec.*`, `Cargo.*`, `*.csproj`.
- No es una regla interna de relevancia: solo un atajo explícito que la IA pide.

## Tareas

- [x] Grupos y traducción a globs; combinación con `--include`/`--exclude`.
- [x] CLI y MCP (`only` como enum).
- [x] Tests: `--only docs` solo trae `.md`; `--only code` no trae `.md`; `--only tests` trae un `mod tests` inline de un `.rs`; `--only code,-tests` no lo trae; `FILTER` muestra la expansión.
- [x] A-controles `only` del paso 00 (q04, q05, q07).
- [x] README EN/ES y `cli.md`.

## Aceptación

- `--only code` equivale en resultados a su expansión escrita a mano.
- Se conserva si en A-controles es al menos tan bueno como `--exclude "*.md"`; si no aporta, se habla con el usuario (alternativa o se saca).

## Implementado

- `scope.rs` (nuevo): `Group`, `Scope::parse` (`code,-tests`; un grupo pedido y quitado a la vez es error). `code`/`docs`/`config` por extensión al recorrer (`Scope::allows_path` en `walk.rs`, cuenta en `excluded_files`); `tests` por fragmento (`Frag::is_test`) en `retrieve.rs::apply_scope`, antes del ranking.
- **Cambio frente al paso:** no se traduce a `--include`/`--exclude`, porque los `include` se combinan en OR y `--only code --include lib/` tiene que ser las dos cosas. En compact se muestra `only: code -tests`; la expansión de cada grupo va solo en JSON (`filters.only_expansion`), para no gastar ~85 tokens por llamada.
- CLI `--only` (acepta `-tests`) y MCP `only` (enum con y sin `-`).

## Verificación

- `scope.rs::tests` (2) y en `search.rs`: `--only docs`/`--only code` por tipo, `FILTER` y `only_expansion`, `--only tests` trae un `mod tests` inline y `code,-tests` lo quita, grupo desconocido → error. `mcp.rs` actualizado con los parámetros nuevos. Suite completa, fmt y clippy en verde (junto con el paso 03).
- A-controles (`s02`), `--only code` frente a `--exclude "*.md"`: empate. Mejor en q07 natural (161 contra 1012 tokens, ambos sin la decisiva); peor en q05 natural (1498 contra 956 tokens, ambos con la decisiva visible) y en q07 code (absent contra ref); igual en q04 y q05 code.
- **Decisión:** pendiente con el usuario (acuerdo 2026-11-30: sin mejora se habla). A favor: `tests`/`-tests` por fragmento y `docs` no tienen equivalente con globs. Se resuelve en el paso 08.

Docs: cli.md (`--only`: grupos, AND con los filtros, `only_expansion`); README EN/ES (tabla de flags).
