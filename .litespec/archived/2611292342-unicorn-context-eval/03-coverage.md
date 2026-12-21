# 03 COVERAGE honesto

**Resultado:** `COVERAGE` distingue términos visibles de términos que solo están en refs o en la parte recortada. Una respuesta sin contenido solo muestra ✓ por el nombre o la firma visibles.

- Hoy: `term_coverage` (`crates/unicorn-core/src/context.rs`) cuenta `Ranked.present`, calculado sobre el candidato completo (`retrieve.rs`, `ranked_from`/`mentions`), e incluye refs y fragmentos recortados. `render_coverage` (`render.rs`) imprime `✓n` o `✗`. Medido en la base: 30 % de los ✓ no visibles.
- Decisión: `TermCoverage` pasa a `visible` (fragmentos cuyo **contenido entregado** contiene el término; mismo criterio de tokens que `present`) y `refs` (entregados sin el término visible pero con él en el candidato). Render: `term ✓2`, `term ✓1+2ref`, `term ref2`, `term ✗`. Se quita `delivered`.
- JSON: `coverage[]` con `term`, `visible`, `refs`, `candidates`; `schema_version` 3 (sin retrocompatibilidad, no hay nada publicado).
- Debe valer sobre el contenido final (después de extractos, paso 05): calcularlo a partir de los `Fragment` entregados, no de `Ranked`.

## Tareas

- [x] Calcular la cobertura visible sobre el contenido entregado; actualizar modelo, render y JSON.
- [x] Tests: refs solas → sin ✓; término solo en la parte recortada → `ref`; snapshots de `context.rs` y `tests/search.rs`.
- [x] Skill (línea COVERAGE), `SEARCH_GUIDE` y README EN/ES; `cli.md` cuando cierre.

## Aceptación

- `visible.py`: términos ✓ no visibles = 0 en las 13 preguntas y en los tres estilos.
- fmt, clippy (también `--no-default-features`), `cargo test --workspace`.

## Evidencia (2026-11-29)

- `visible_tokens` + `term_coverage` en `context.rs` calculan sobre el `Fragment` entregado (símbolo, firma mostrada, esquema y contenido) con `unique_tokens`; `refs` = entregados con `present` pero sin el término visible. `TermCoverage {term, visible, refs, candidates}`; `render_coverage` imprime `✓n`, `✓n+mref`, `refm` y `✗`. `schema_version` 3.
- Tests nuevos: `coverage_separates_visible_terms_from_terms_only_in_refs`, `coverage_counts_a_term_cut_from_a_truncated_fragment_as_ref`; ajustados `tests/search.rs` (campo `visible`, versión 3). `cargo test -p unicorn-core --lib context` 36/36; `-p unicorn-cli --test search --test read` 47 + 10.
- A (`visible.py`, solo cuenta el símbolo de la cabecera, no la lista `[términos]`): términos ✓ no visibles base 9 + 4 + 0 → **0 + 0 + 0** (natural, código, regex); decisivas iguales (2/4/12 de 19); tokens medios ±1 %.
- Ejemplo: q02, primera consulta del agente: `autosave ✓3` con 4 refs → `autosave ref3`.
- `visible.py` cambió su criterio en este paso (antes no contaba el nombre del símbolo); la base de 01 se recalculó con el criterio nuevo.

Docs: cli — `COVERAGE` separa visible (`✓n`) de solo en refs o recortado (`refm`); se calcula sobre lo entregado; JSON `coverage[]` con `visible`, `refs`, `candidates` (`schema_version` 3).
