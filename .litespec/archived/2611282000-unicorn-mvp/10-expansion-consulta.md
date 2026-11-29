# 10 — Expansión de consulta sin modelos (PRF, stemming, sinónimos)

Estado: done (código; medición trasladada a 13) · Prerrequisitos: 12 (reordenado: 12 se adelantó por latencia)
Owner: litespec-medium, intento 1 (Codex). Medición y selección por calidad diferidas por el usuario; realizar solo smoke básico. Conservar controles independientes para medir luego.
Execution: medium | review: deriva de la consulta (que la expansión no traiga ruido)

## Motivo (07c)

F1: el vocabulario de la consulta no coincide con el del código, como en "revoked" frente a 404/410, o en una consulta en inglés sobre docs en español (c1, c3, d2).

## Decisiones

- **PRF/RM3:** tras la primera pasada se toman los 5 mejores fragmentos y se extraen los 8 términos con mayor TF·IDF en ellos que no estén en la consulta, priorizando identificadores. Se hace una segunda pasada con peso 0.3 para esos términos. Solo se aplica a consultas de lenguaje natural (ruta `text`) y cuando la primera pasada tiene cobertura < 1.0.
- **Stemming:** algoritmo Snowball para inglés y español (crate `rust-stemmers`), aplicado al índice de tokens y a la consulta, conservando el token original.
- **Sinónimos de código:** `synonyms.rs` con unos 100 grupos curados, que se aplican con peso 0.5. Incluye:
  - Equivalencias como delete/remove/purge/drop, expire/ttl/timeout, 404/notfound, 410/gone, auth/login/session y retry/backoff.
  - Pares español/inglés básicos como sesión/session, borrar/delete, ubicación/location, notificación/notification, usuario/user y caducar/expire.
- **Transparencia:** cuando hay expansión, la cabecera muestra `EXPANDED: +t1,+t2` (y en JSON `expanded: [...]`).

## Tareas

- [x] `expand.rs` (nuevo): PRF, stemming y sinónimos, con tests.
- [x] Integración en `retrieve` y en la cabecera.
- Trasladada a 13 (revisión del usuario, 2026-11-28): `eval` antes y después y decisión de defaults.

## Aceptación

- Código: técnicas independientes y opt-in (`--stem`, `--synonyms`, `--prf`), `EXPANDED` en la salida, tests en verde.
- Las métricas (R@10 ≥ 0.80, nDCG@10 ≥ 0.58, sin empeorar n1–n4) y los defaults se deciden en 13.


## Verificación (principal, 2026-11-28, solo compilación y smoke por directiva del usuario)

- Código presente: `expand.rs` (`Synonyms`, `Stems` Snowball en/es, `feedback` PRF TF·IDF), `synonyms.rs` (~105 grupos), integración en `retrieve.rs::search_with`, `prefilter.rs` (claves de raíz para FTS5), `EXPANDED:` en compact/JSON. Flags `--stem`, `--synonyms`, `--prf` opt-in (por defecto desactivadas).
- `cargo build/test --workspace` OK (130 core + 38 integración); clippy: 2 avisos (`expand.rs:85` `bool::then` en `filter_map`; `retrieve.rs:550` `process_file` con 8 argumentos). Smoke CLI: `search "deleting expired sessions" --stem --synonyms --prf` funciona y muestra `EXPANDED`.
- Pendiente:
  - Faltan tests de stemming, sinónimos y PRF (la tarea pide "con tests"; los de `expand.rs` son solo de la segunda pasada de 09).
  - `EXPANDED` expone raíces internas (`+delet,+expir`); conviene mostrar el término original.
  - Los sinónimos solo se activan con la forma exacta (`deleting` no dispara el grupo `delete`); valorar aplicarlos sobre la raíz.
  - Con `--stem`, `process_file` no descarta por regex y tokeniza todas las líneas de cada archivo (riesgo de latencia sin índice; sin medir).
  - `eval` por técnica y decisión de defaults: diferidos por el usuario.

Correcciones (principal, 2026-11-28, autorizadas por el usuario: "Sí, corrígelo"):
- Tests añadidos: unitarios en `expand.rs` (sinónimos exactos e inflexionados, cobertura parcial, stems en/es, variantes informadas, PRF) e integración `expansion_flags_find_inflections_and_synonyms_only_when_enabled`.
- Los sinónimos también se activan por raíz Snowball (`deleting` → grupo `delete`).
- `EXPANDED` informa la variante hallada en el documento (`+expiration`), no la raíz interna; máximo 8 variantes.
- Clippy: `forms` sin `bool::then`; `process_file` recibe `Matching` (4 campos) en lugar de 8 argumentos.
- `cargo test --workspace` 135 core + 39 integración OK; clippy y fmt limpios.
- Sigue pendiente (diferido por el usuario): `eval` por técnica, decisión de defaults y latencia de `--stem` sin índice.

Docs: búsqueda — `expand.rs` implementa sinónimos (`synonyms.rs`, peso 0.5, también por raíz Snowball), stemming en/es (`rust-stemmers`, claves de raíz para FTS5 en `prefilter.rs`) y PRF (8 términos TF·IDF de los 5 mejores, peso 0.3, solo si la cobertura < 1). Las tres son opt-in por flag; `EXPANDED:` muestra las variantes del documento.
