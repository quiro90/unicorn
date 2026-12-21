# MiniMax Code y Antigravity

Explore confirmado. El usuario pidió implementar hooks como en los demás clientes y retirarlos al desmarcar y desinstalar. Implementación autorizada para ambos. Archivo autorizado el 2026-12-11 («no quiero que queden spec pendientes de archivar»). Estado **done** (2026-12-11).

Continuidad extend, compatibilidad required. Mantener skills, perfiles, permisos, otros clientes y configuración ajena. Reutilizar Agent, hookSpec y removeIntegration. La referencia hooks.md de MiniMax Code 0.8.0 y https://antigravity.google/docs/hooks/ permiten contexto inicial y reescritura de terminal, sin reemplazo de salida de terminal.

## 01 Integración completa (done, sin prerrequisitos)

- [x] Adaptar hook/agent.rs y pre_tool. Comprobar con eventos de ambos protocolos que rg se envuelve una vez, una escritura pasa intacta y SessionStart entrega la guía.
- [x] Registrar en installer/clients.go y fusionar hooks.json por perfil MiniMax y global de Antigravity. Verificar con pruebas del Manager la reaplicación, poda y desinstalación sin duplicados ni pérdida de entradas ajenas, incluyendo archivos desactivados.
- [x] Actualizar hook.md, instalador.md y estado.md. Verificar con pruebas Rust y Go aisladas, formato y análisis estático. Pendiente de medición opcional en clientes reales.

Verificación de conjunto con los cambios concurrentes del Manager presentes, sin superposición. Pasaron cargo fmt --all --check, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace (681), gofmt -l ., go vet ./... y go test ./... (installer). Tras centralizar el formato en Agent se repitieron formato, Clippy y las 55 pruebas de unicorn-cli. Las pruebas de rutas, procesos y enlaces necesitaron ejecutarse fuera del aislamiento de Windows. El binario debug con UNICORN_HOME temporal reescribió rg hello src y devolvió la guía para los dos protocolos. No emitió cambios para echo hi > file. TestMiniMaxAndAntigravityLifecycle y TestMixedHookGroupKeepsOtherHandlers cubren limpieza y convivencia. Pendiente validación y latencia en sesiones reales.

Docs: hook.md, instalador.md, estado.md y ambos README. Eventos de inicio y terminal, ubicación de archivos y retirada selectiva.

## Revisión posterior (2026-12-11, autorizada: «si corregi todo»)

- Antigravity exige `decision` en `PreToolUse` y, según un reporte de terceros, una salida vacía rechaza la herramienta. Sin cambios, `pre-tool` de Antigravity responde `{"decision":"allow"}` (`Agent::pre_tool_pass`), también con un evento ilegible. MiniMax sigue sin salida.
- Se quitó el permiso `0o600` del `hooks.json` de MiniMax: no hay documentación que lo exija. `rewriteFile` vuelve a su firma sin permiso.
- `stripEmptyContainer` compara contenido (`isTrue`, `isEmptyObject`) en vez de texto; `TestStripEmptyContainerIgnoresFormatting` lo cubre.
- `enableMiniMaxHooks` pasa a `ensureHooksEnabled` (lo activa el campo `requiresEnabled`), y se ordenaron los comentarios de `hooks.go` y la fecha de documentación en `clients.go`.
- Pendiente en una sesión real de Antigravity: que un comando que no es lectura corra normal con `allow`.
