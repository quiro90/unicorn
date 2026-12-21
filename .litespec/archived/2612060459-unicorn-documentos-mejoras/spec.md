# Documentos y comprimidos: mejoras de la revisión

Estado del cambio: **done**. Archivo autorizado por el usuario el 2026-12-06 («Sí, archivalo»); archivado el 2026-12-06. Iniciado el 2026-12-06. Implementación autorizada por el usuario el 2026-12-06 («haz las mejoras en un nuevo spec, son importantes (todas las que viste)»). El archivo no está autorizado.

Sigue a [2612060428-unicorn-documentos-comprimidos](../../archived/2612060428-unicorn-documentos-comprimidos/spec.md).

## Objetivo

Cerrar los puntos flojos que dejó la revisión del cambio anterior:

1. El `Read` nativo de Claude Code sobre un documento o un comprimido devuelve basura: el hook tiene que mandar a `unicorn cat`.
2. Cada `rg`/`find` real recorre el árbol por segunda vez para sumar documentos y comprimidos, aunque no haya ninguno.
3. Quedan tres expansiones de comprimidos parecidas y dos lectores de zip.
4. Las fechas de Excel salen como el número de serie.
5. La guía de la skill no tiene margen (449 de 450 tokens) y no nombra los documentos.
6. La portabilidad (Linux, macOS) no se verificó.

## Acuerdo (Explore)

El usuario pidió hacer todas las mejoras de la revisión en un spec nuevo. Las decisiones que siguen salen de la revisión y de la documentación de Claude Code.

- **`Read` nativo:** el matcher solo filtra por nombre de herramienta, y lanzar el hook cuesta unos 85 ms por llamada en Windows (por eso `Read` no está en el matcher, `hook.rs::file_tool`). La documentación de hooks (verificada con `unicorn web` el 2026-12-06) admite en cada handler un campo `if` con **una** regla de permisos (`"Edit(*.ts)"`): el hook corre solo si coincide. Se registra un handler por extensión. Solo Claude Code tiene `if`; en Gemini y Qwen agregar `read_file` costaría ese tiempo en cada lectura, así que no se registra.
  - **Supuesto:** una versión de Claude Code sin `if` lo ignora y lanzaría el hook en cada `Read`. El resultado sigue siendo correcto, porque la CLI solo niega documentos y comprimidos, pero cada lectura costaría ~85 ms.
- **Segundo recorrido:** antes de sumar, un recorrido en paralelo que solo mira nombres junta los documentos y comprimidos del alcance, con las mismas reglas de ocultos, ignore y profundidad de la herramienta. Si no hay ninguno, no se suma nada; si hay, el motor interno trabaja solo sobre esa lista. (Revisado al aplicar el paso 02: un chequeo con salida temprana no alcanzaba, porque cuando hay un comprimido el motor interno volvía a recorrer todo el árbol.)
- **Portabilidad:** la CI de release corre `cargo test --workspace` en Ubuntu, Windows y macOS (`.github/workflows/release.yml`). No se puede correr acá; se revisa el código sensible a separadores y se deja como verificación de la próxima release.

## Continuidad

- **extend:**
  - `crates/unicorn-cli/src/hook.rs` (negar `Read` de documentos y comprimidos en Claude);
  - `installer/hooks.go` y `clients.go` (handlers con `if`);
  - `run/real.rs::with_opaque`, `walk.rs` (chequeo de alcance);
  - `content/office/xlsx.rs` (fechas);
  - `skills/unicorn/SKILL.md`.
- **replace:**
  - las expansiones separadas de `walk.rs::expand`, `builtin/files.rs::archive_visits` y `builtin/search.rs::archive_files` pasan a usar `archive::Listing::under`;
  - `content::exists` e `is_file` usan `Listing::has` y `has_file`;
  - `office::Package::part` y `archive::read_zip` comparten la lectura de una entrada de zip.
- **preserve:** salidas actuales de todos los comandos; los tests del cambio anterior.
- **Compatibilidad:** not-applicable. La configuración de hooks del Manager se reescribe al reinstalar (`isUnicornGroup`).

## Aceptación global

- En Claude Code, `Read` de `x.docx` o `x.zip` se niega con `unicorn cat x.docx --words "…"` (o `unicorn ls x.zip`), y `Read` de `a.rs` o `a.pdf` no lanza el hook. La configuración que escribe el Manager tiene los handlers con `if`.
- Un `rg` o `find` real en un árbol sin documentos ni comprimidos no corre el motor interno.
- Una celda con formato de fecha sale como `2026-12-06` (o `2026-12-06 14:30`).
- La guía de la skill menciona documentos y comprimidos y queda por debajo de 450 tokens.
- Pasa la verificación de AGENTS.md: Rust, Go y, si cambia, el frontend.

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| 01 | [Hook: `Read` nativo de documentos y comprimidos va a `unicorn cat`/`ls`](01-hook-read.md) | — | done |
| 02 | [Sin segundo recorrido cuando el alcance no tiene documentos ni comprimidos](02-un-recorrido.md) | — | done |
| 03 | [Una sola forma de recorrer un comprimido y de leer una entrada de zip](03-unificar.md) | — | done |
| 04 | [Fechas de Excel como fecha](04-fechas-excel.md) | — | done |
| 05 | [Guía de la skill con margen, y repaso de portabilidad](05-skill-portabilidad.md) | 01 | done |

## Verificación global

2026-12-06, en Windows: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace` (436 tests del núcleo, más los de la CLI y `web_sources`) pasan; `gofmt -l .` vacío, `go vet ./...` y `go test -count=1 ./...` pasan. El frontend no cambió. Pendiente: la corrida de la CI de release en Ubuntu y macOS.

## Cierre

- **Docs:** `docs/hook.md` (grupo `Read` con `if`, `opaque_read`), `docs/cli.md` (recorrido que junta documentos y comprimidos y su costo; fechas de Excel), `README.md`/`README.ES.md` (el hook manda el `Read` de documentos y comprimidos a unicorn), `docs/index.md` (pendientes: medir en release, CI en Ubuntu y macOS; se quita la lectura de documentos nombrados, ya hecha).
- **Verificación:** la de la sección anterior; todos los pasos en `done`.
- **Limitaciones:** fechas de Excel anteriores al 1 de marzo de 1900 corridas un día; en Unix, `\` en un nombre detrás de un comprimido; la corrida de la CI en Ubuntu y macOS queda pendiente en `docs/index.md`.
