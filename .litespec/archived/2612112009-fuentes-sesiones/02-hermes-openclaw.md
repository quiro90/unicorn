# 02 · Leer sesiones de desarrollo de Hermes Agent y OpenClaw

**Resultado.** Una conversación de desarrollo con un proyecto inequívoco produce notas desde SQLite local. Los chats privados, canales ajenos al proyecto y automatizaciones no entran. Requiere de 01 la reconstrucción de ramas por `id` y `parentId`.

## Tareas

- [x] Reemplazar la ruta virtual `<base>#<id>` de OpenCode por un tipo explícito en `history::Source`: archivo, o sesión dentro de una base. Resolver el lector en un solo lugar, en vez de repetir una condición por agente en `transcript::read`, `stamp` y `head_hash`. Migrar OpenCode en este paso, sin cambiar su comportamiento.
- [x] Obtener tamaño y fecha de todas las sesiones de una base con una consulta al descubrirlas. Hoy `opencode::stamp` abre una conexión por sesión en cada pasada. Leer mensajes solo de las que cambiaron.
- [x] Reutilizar `sessions/agents.rs::read_only`. Consultar solo tablas y columnas necesarias de conversación. No consultar credenciales, perfiles de autenticación, prompts del sistema ni adjuntos. Respetar raíces y perfiles de `installer/clients.go` e `installer/profiles.go`, sin depender del instalador.
- [x] Hermes Agent. Detectar `state.db` en `HERMES_HOME` o `~/.hermes` y en `<principal>/profiles/<nombre>/` identificado por `config.yaml`. La tabla `sessions` documenta `source`, `cwd`, `git_repo_root` y `parent_session_id`. [Almacenamiento de sesiones](https://hermes-agent.nousresearch.com/docs/developer-guide/session-storage).
- [x] Hermes, atribución. Admitir solo orígenes de desarrollo comprobados y excluir mensajería, aunque tengan `cwd`. Sin `cwd` o con uno compartido por defecto, omitir. Tratar `parent_session_id` como vínculo de continuación, porque la compresión divide sesiones. Confirmar si una división copia mensajes.
- [x] OpenClaw. Resolver `OPENCLAW_STATE_DIR`, `~/.openclaw` y perfiles `~/.openclaw-<nombre>` identificados por `openclaw.json`. Leer `agents/<agentId>/agent/openclaw-agent.sqlite`. [Almacenamiento](https://docs.openclaw.ai/reference/session-management-compaction/store), [eventos](https://docs.openclaw.ai/reference/session-management-compaction/schema) y [separación de datos](https://docs.openclaw.ai/gateway/security/secrets-and-storage).
- [x] OpenClaw, eventos. La cabecera trae `id`, `cwd` y `parentSession`; las entradas forman un árbol. Reutilizar la reconstrucción de ramas de Pi. Tratar `supersedesEntryId` como la misma intervención reescrita. Usar solo `message` de usuario y asistente.
- [x] OpenClaw, atribución. Un gateway o agente compartido no prueba pertenencia. Omitir orígenes privados, tareas programadas y contextos ambiguos. Sin JSONL histórico ni conexión al gateway.
- [x] Documentar cobertura, perfiles, restricciones y verificaciones pendientes en `.litespec/docs/memoria.md` e `index.md`. Distinguir soporte de hooks y lectura de sesiones.

## Verificación requerida

- [x] OpenCode conserva sus pruebas y resultados tras el cambio de tipo. Una pasada sin cambios abre cada base una vez, sin importar cuántas sesiones tenga.
- [x] Aplicar la matriz del índice a ambos. Crear dos perfiles con el mismo ID de sesión, una conversación de proyecto, un canal privado y una automatización con el mismo directorio predeterminado. Solo se extrae el intercambio de desarrollo atribuible.
- [x] Sesión de Hermes dividida por compresión y entrada de OpenClaw reescrita: el tramo común se extrae una vez y lo nuevo se conserva.
- [x] Datos señuelo fuera de las columnas permitidas, que no aparecen en extracción, notas ni diagnósticos. Base ocupada, esquema desconocido y lectura posterior correcta.

**Evidencia** (12 de diciembre de 2026, Windows, datos sintéticos según el esquema público). Hermes: cuentan `cli`, `tui`, `desktop` y `acp`; una división copia mensajes y `message_uid` no cambia. OpenClaw: cuenta `created_via = 'operator'`, sin canal de mensajería y con `project_id` que no sea `workspace:`. Los eventos largos van en Zstandard, así que también usa `ruzstd`. Pruebas `only_development_sessions…`, `a_compacted_hermes…`, `only_openclaw_sessions…`, `a_rewritten_openclaw…`, `a_listed_session_is_not_opened_again…`, `a_busy_base…` y las de OpenCode. Pasan.

**Docs:** `memoria.md`: `history::Location`, una consulta por base, orígenes admitidos y excluidos de ambos.
