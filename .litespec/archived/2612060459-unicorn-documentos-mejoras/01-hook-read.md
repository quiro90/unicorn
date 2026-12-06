# 01 · Hook: `Read` nativo de documentos y comprimidos va a `unicorn cat`/`ls`

## Resultado

En Claude Code, `Read` de un `.docx`, `.xlsx`, `.pptx`, `.odt`, `.ods`, `.odp`, `.zip`, `.7z`, `.tar`, `.tgz` o `.tar.gz` se niega con el comando que lo reemplaza:
- documento: `unicorn cat FILE --words "…"`;
- comprimido: `unicorn ls FILE`.

`Read` de cualquier otro archivo (código, PDF, imagen) no lanza el hook.

## Decisiones locales

- **CLI:** `hook.rs::pre_tool` agrega una regla para `(Agent::Claude, "Read")` con `file_path`. Decide con `content::is_opaque` (`unicorn_core`) y responde con `deny_for`. Para cualquier otro archivo devuelve `None`, por si una versión sin `if` lanza el hook igual.
- **Manager:** `hookEvent` admite condiciones `if` (nuevo). El cliente Claude Code suma un grupo `PreToolUse` con matcher `Read` y un handler por extensión (`"if": "Read(*.docx)"`…). `isUnicornGroup` reconoce los dos grupos al reinstalar.

## Tareas

- [x] `hook.rs`: negar `Read` de documentos y comprimidos en Claude, y ajustar el comentario de `native_search` y `file_tool`.
- [x] `installer/hooks.go` y `clients.go`: handlers con `if`, y reinstalar sin duplicar.
- [x] Tests:
  - CLI: `Read` de `x.docx` se niega con `unicorn cat`, `x.zip` con `unicorn ls`, `a.rs` y `a.pdf` no; Gemini y Qwen `read_file` no cambian;
  - Go: el JSON escrito tiene un handler por extensión con `if`, y reinstalar no duplica.
- [x] Docs: `hook.md` (qué escribe el Manager y la negación de `Read`).

## Aceptación y verificación

- `cargo test -p unicorn-cli`, `go test ./...`.
- Manual, a cargo del usuario: reinstalar con el Manager y pedirle a Claude que lea un `.docx`.

## Resultado de la aplicación (2026-12-06)

- **CLI:** `hook.rs::opaque_read` responde a `(Claude, "Read")` según la extensión (`office::Kind::of`, `archive::Format::of`). Niega con `unicorn cat PATH --words "<key terms>"` o `unicorn ls PATH`; cualquier otro archivo pasa (`None`).
- **Manager:**
  - `hookEvent.when` (nuevo) y `opaqueReads`: grupo `Read` con 11 handlers `"if": "Read(*.ext)"`;
  - `hookGroup` escribe un handler por condición;
  - `mergeHooks` quita todos los grupos de unicorn y agrega los nuevos, porque un evento puede tener varios.
- **Checks:**
  - `cargo test -p unicorn-cli`: 23 + 8 ok, con el test nuevo `reading_a_document_or_archive_goes_to_unicorn`;
  - `go vet` y `go test ./...` ok: `TestHooksCreateMissingFile` con el grupo `Read`, conteo en `KeepOtherHooks…`, y reinstalación de Claude sin duplicar en `ReinstallReplacesWithoutDuplicating`.
- **Supuesto sin verificar:** que la versión instalada de Claude Code respete `if`. Si lo ignora, el hook se lanza en cada `Read`, con el mismo resultado pero ~85 ms por lectura.

Docs: hook (grupo `Read` con `if` y la negación de `opaque_read`).
