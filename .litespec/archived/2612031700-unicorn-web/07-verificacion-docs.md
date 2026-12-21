# 07 Verificación, docs y v0.3.1

**Resultado:** todo verificado, la versión en 0.3.1 y la documentación consistente con el rumbo nuevo.

## Tareas

- [x] Verificación global de `spec.md` (Rust y Go).
- [x] Versión **0.3.1** en `Cargo.toml` del workspace y `Cargo.lock`. Donde los docs dicen "v0.3.0", pasar a "v0.3.1" (la 0.3.0 no se publica).
- [x] Docs (pedido explícito del usuario):
  - [x] `.litespec/docs/index.md`: principio nuevo (ordenar, quitar ruido y resumir siempre; local + web; documentos a futuro; sin LLM propios, API de terceros opcionales), punto 21 y la idea futura de un modelo que resuma.
  - [x] `.litespec/docs/fuentes.md`: reescrito (WSM, API inteligentes, salida, claves, seguridad).
  - [x] `.litespec/docs/semantica.md`: solo potion, obligatorio; sin Qwen ni reranker.
  - [x] `.litespec/docs/instalador.md`: todo a nivel usuario, perfiles de Claude Code y Codex, dos etapas de API, hook y skill siempre, copia, desinstalación y modo desatendido; sin alcance por proyecto.
  - [x] `.litespec/docs/cli.md`: superficie `web`, `unicorn.toml` nuevo, hook web.
  - [x] `README.md` y `README.ES.md`.
- [ ] Prueba a mano en Windows (usuario): la de la aceptación general de `spec.md`. Excluida del cierre (usuario, 2026-12-04).

## Aceptación

- Verificación global en verde y la aceptación general de `spec.md` cumplida (las pruebas a mano, informadas por el usuario).
- `grep -ri "0\.3\.0\|qwen\|searxng\|AGENTS.md"` en docs y README solo devuelve historia.

## Hecho

- Versión **0.3.1** en `Cargo.toml` (workspace) y `Cargo.lock`.
- Verificación global: `cargo clippy --workspace --all-targets -- -D warnings` limpio; `cargo test --workspace` en verde (271 + 1 ignorado del núcleo, 17 web, 18 + 7 del CLI); `go vet ./...` y `go test ./...` del instalador en verde.
- Docs:
  - `index.md`: principio nuevo (ordenar, quitar ruido y resumir, local y web; sin LLM propios; API de terceros opcionales; documentos como próximo frente), tabla de notas, menciones de 0.3.0 → 0.3.1, punto 21 implementado y punto 22 (idea futura: un modelo que resuma).
  - `fuentes.md`: reescrito (frente `web`, WSM, API inteligentes con ids y formatos, resumen extractivo, claves por proveedor, límites).
  - `semantica.md`: solo potion, obligatorio; sin Qwen, reranker ni compilación nativa.
  - `instalador.md`: todo a nivel usuario, flujo con modificar/desinstalar, perfiles de Claude Code y Codex, dos etapas de API, claves por proveedor, skill siempre, copia y autoborrado, flags nuevos.
  - `cli.md`: superficie `web`, hook de la web nativa, flags de `eval`, `[web]`/`[web.keys]`/`[web.models]`, skill en todos los clientes.
  - `README.md` y `README.ES.md`: descripción, web, motor, integración, instalación (asistente, flags, modificar), configuración, hook a mano, compilación sin CMake/libclang, sin SearXNG, ejemplos de versión 0.3.1. Se corrigió además "Seguro por defecto", que decía que las escrituras se rechazan (desde `unicorn-salida-por-etapas` corren tal cual).
- `grep -ri "0\.3\.0|qwen|searxng|AGENTS.md"` en docs y README: solo historia (y el cliente "Qwen Code").
- Pendiente: la prueba a mano en Windows (aceptación general de `spec.md`), que hace el usuario.

Docs: index, fuentes, semantica, instalador, cli, README, README.ES.
