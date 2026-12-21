# 07 · Documentación y textos al día

Requiere: 01–06.

## Resultado

La documentación viva, los README y el Manager dicen qué agentes lee la memoria de sesiones y en qué orden procesa.

## Tareas

- [x] `.litespec/docs/memoria.md`: agentes soportados con su raíz y variable de entorno; política de salteo; orden recientes/atrasados con 48 h y reserva de un cuarto, y el porqué (retomar sesiones; los agentes borran a los 30 días); OpenCode por `seq`; la memoria de archivos sigue con Claude y Codex. Formatos no verificados con datos reales marcados como tales.
- [x] `.litespec/docs/estado.md`: qué archivos de otros agentes lee Unicorn (solo lectura), incluidas las bases SQLite de MiniMax y OpenCode.
- [x] `README.md` y `README.ES.md`: donde digan «Claude Code y Codex» para la memoria de sesiones, la lista nueva.
- [x] `AGENTS.md` («Memoria de sesiones … conversaciones de Claude Code y Codex»): actualizar a «de los agentes de programación» o la lista corta.
- [x] `installer/frontend/src/views/Sessions.svelte:170` («lee los historiales de tus agentes»): ya es genérico; revisar que no nombre solo Claude/Codex en otras vistas (`rg "Codex" installer/frontend/src`).
- [x] Verificación global de `AGENTS.md`.

## Aceptación

- Ningún texto de usuario ni doc dice que la memoria de sesiones lee solo Claude Code y Codex.
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `npm run check`/`build`, `gofmt`/`go vet`/`go test` en verde.

## Resultado (2026-12-07)

- `memoria.md`: sección «Agentes» con tabla, orden del lote (`run::plan`), mejoras y pendientes; `estado.md`: historiales de otros agentes en solo lectura; README es/en, `index.md` y `AGENTS.md`: lista de agentes. Las vistas del Manager ya hablaban de «tus agentes» en general; las menciones a Claude Code y Codex que quedan son de perfiles de instalación, no de la memoria.
- Verificación global en `spec.md`.
