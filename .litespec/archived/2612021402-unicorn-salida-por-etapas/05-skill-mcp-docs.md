# 05 Skill, MCP y documentación

**Estado:** done (2026-12-02). Prerrequisitos: 01, 02, 03, 04.

**Resultado:** la skill y la descripción del MCP explican, en pocas líneas y sin omitir nada, cómo se usa Unicorn, qué esperar en `--words`/`--weight` y cómo leer la salida por etapas. README y docs vivas cuentan lo mismo.

## Contrato

- `skills/unicorn/SKILL.md` es la fuente única: el MCP la usa vía `run::guide` (`crates/unicorn-core/src/run/mod.rs`) y el instalador la copia (`installer/skill.go`). Breve y concisa; se acepta gastar unos tokens más si evitan reintentos.
- Cambios de contenido:
  - Sacar "read-only" y "downloads are saved and confirmed" contradictorios: escrituras, envíos y descargas corren tal cual en la herramienta real.
  - Sin tuberías ni redirecciones (`| wc -l`, `| head`, `>`): no se interpretan; las cabeceras ya traen los totales.
  - Un ejemplo mínimo de salida por etapas (≤ 6 líneas): `-- high relevance`, `-- low relevance`, `-- omitted N files`.
  - Strikes: tras 2 vacíos o 3 débiles, `STOP` = responder con lo que hay o cambiar el enfoque.
  - Mantener lo que hoy funciona: comandos por grupo, `FILE:A-B`, `FILE#name`, `web`, y la explicación de `--words` y `--weight`.
- `crates/unicorn-cli/src/mcp.rs`: la descripción del parámetro `command` sigue corta; revisar que el ejemplo use la sintaxis final.

## Tareas

- [x] Reescribir `skills/unicorn/SKILL.md` con lo anterior; contar tokens antes y después (anotarlo).
- [x] Revisar `installer/payload/README.md` y los tests de `installer/skill_test.go` que comparan texto.
- [x] Docs vivas:
  - [x] `.litespec/docs/cli.md`: salida por etapas, omisiones, strikes sin `STATUS:`, paso directo de lo que no es lectura (solo `tail -f` rechazado), conteos con total, Linux/macOS.
  - [x] `.litespec/docs/busqueda.md`: relación con sinónimos/`--weight`/semántica y omisión.
  - [x] `.litespec/docs/semantica.md`: activación por palabras conceptuales, ventanas, texto alrededor de coincidencias, resultado de la medición del paso 03.
  - [x] `.litespec/docs/fuentes.md`: curl/iwr sin rechazos; salida web por etapas.
  - [x] `.litespec/docs/index.md`: entrada del cambio (punto 13 y 15) y enlace a este spec.
- [x] `README.md` y `README.ES.md`: ejemplos de salida y la frase de solo lectura.
- [x] `bench/prompts/variants/` y `bench/README.md`: si mencionan `STATUS:` o solo lectura.

## Aceptación

- `rg -n "read-only|solo lectura|STATUS:" skills README.md README.ES.md .litespec/docs installer/payload crates/unicorn-core/src/run` no encuentra textos que contradigan el comportamiento (salvo menciones históricas en `bench-dev/`).
- La skill entra en una pantalla (≈ 40 líneas) y el MCP muestra el mismo texto.
- `go test` del instalador y `cargo test --workspace` en verde.

## Hecho

- `skills/unicorn/SKILL.md` (fuente única de la skill, el MCP y `AGENTS.md`): sin "read-only"; escrituras y envíos "run as-is and come back unranked"; sin tuberías ni redirecciones (las cabeceras traen los totales); ejemplo de 6 líneas de la salida por etapas; `--words` omite lo que no comparte nada; `TRY`/`STOP`. 38 líneas, ~944 tokens (antes 30 líneas, ~786): +158 tokens a cambio de menos reintentos, como pidió el usuario.
- `crates/unicorn-cli/src/main.rs`: la ayuda nombra `sed` (no `sed -n`). `mcp.rs` sin cambios (el ejemplo ya usaba la sintaxis final). Tests que comparaban el inicio de la skill: `run::tests::every_command_in_the_skill_is_whitelisted` y `cli::the_mcp_server_has_one_tool_described_by_the_skill`.
- Docs vivas: `cli.md` (paso directo, sin bloqueos, flags GNU/BSD, relación, orden, omisión, salida por etapas, strikes), `busqueda.md` (relación y omisión), `semantica.md` (ventanas y activación), `fuentes.md` (cabeceras web, similitud en extractos, envíos por la herramienta real), `index.md` (punto 16). `README.md` y `README.ES.md`: etapas, ejemplo real del fixture, relación y omisión, strikes, sin bloqueos, Linux/macOS/Windows. `installer/payload/README.md`, `bench/README.md` y `bench/prompts/variants/` no nombraban `STATUS:` ni solo lectura.

Checks: `rg -n "read-only|solo lectura|STATUS:"` sobre skills, README, `.litespec/docs` (sin `bench-dev`), `installer/payload` y `crates/unicorn-core/src/run`: solo quedan menciones históricas (punto 11 y 13 del índice, que cuentan lo que pasó en otros cambios) y el sandbox `read-only` de Codex en `bench/README.md`. `go test` del instalador ok; `cargo test --workspace` ok.

Docs: cli.md — la skill es la única fuente del texto para la IA (skill, MCP, `AGENTS.md`); describe etapas, paso directo y que no hay tuberías.
