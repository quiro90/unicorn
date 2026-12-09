# Revisión de diseño: una sola lectura de cada regla (Rust y Go)

Estado del cambio: **done** (2026-12-09).

## Pedido y acuerdo (2026-12-09)

Pedido: revisar el código con prioridad en Rust (`unicorn-core`, `unicorn-cli`) y después Go (`installer`) para que quien llega pueda seguir una operación, entender la responsabilidad de cada módulo y saber dónde cambiar algo. Primera etapa solo diagnóstico, sin tocar el repositorio.

Diagnóstico entregado en el chat (solo lectura, base `fcba23f` con el árbol de trabajo del 2026-12-09; los números de línea citados son de ese árbol). Cinco hallazgos más dos menores. El usuario respondió: «ok hagamos todo. detalla bien los hallazgos, controles y patrones para no saltar nada mientras este avanzando en el spec, hagamos litespec de todo». El alcance es todo lo diagnosticado, en un spec con un paso por hallazgo. Explore queda confirmado con ese pedido. La pregunta del paso 06 la respondió el usuario: «Pasarlo a dev_log» (2026-12-09).

Autorizaciones: implementación autorizada el 2026-12-09 («Implementar todo»), pasos 01–06. Archivo autorizado el 2026-12-09 («Probado, archivá»).

## Flujos revisados (para no rehacer la exploración)

- **Búsqueda local (Rust):** `unicorn-cli/src/main.rs::run` → `run::execute_in_measured` (huella con `query_fingerprint`, `read_targets`, `stats::measure`) → `run_in` (`tool::reserved`, `Config::load`) → `run/mod.rs::local` (`words_search`, `tool::refusal`, `tool::is_direct`, `analyze::Intent::new` + `set_exact`, `shortcut` o `real::run`, `exclude::apply`, `Recent::load`) → `Paging::{lines, files, counts, content}` → `page::*`. Después, en la CLI: `stats::record` y `memory::record` con el `Sample`.
- **Hook (Rust):** `hook/mod.rs::main` → `respond_to` (`session_start`, `pre_tool` → `tools::denial` o `run::rewrite`) → `Agent::render`; `post_tool_main` → `run::after::reduce` → `reduce_with` → `reorder` / `shrink` → `hits_page` (usa `Paging` con `after_run: true`).
- **Manager (Go):** `install` / `update` / `applySelection` (`install.go`) → `newPlan` (`plan.go`) → `installKeys`, `installPrograms`, `installBase`, `writeApis`, `installIntegrations` (`installSkills`, `installHooks`) → `pruneDeselected`; `writeChecked` y `resetIncompatible` (`unicorn_toml.go`) validan con `unicorn <cmd> --check`; `uninstall` + `detect` (`uninstall.go`).
- **No revisado a fondo:** `run/web`, `distill`, `retrieve`, `neural`, `memory/sessions`, `index`; en Go `llama.go`, `schedule.go`, `sessions.go` y el frontend fuera de la tabla de perfiles.
- **Dirección de dependencias verificada:** `unicorn-core` no depende de la CLI (sin `clap` ni `unicorn-cli`). En Go, red, claves, CLI, `llama` y tarea programada se inyectan por `environment`. No hay inversiones; no se agregan capas.
- **Docs contrastadas sin contradicciones:** `busqueda.md` (relación, definición protegida), `hook.md` (`post-tool`), `cli.md` (estadísticas, strikes), `instalador.md` (perfiles).

## Alcance

| Paso | Hallazgo | Dónde |
|---|---|---|
| 01 | Tres lecturas distintas del patrón de una búsqueda; `rg --files src` y `rg -f p.txt src` toman `src` como patrón | `run/mod.rs`, `run/builtin/search.rs`, `run/real.rs` |
| 02 | La intención se configura a mano en dos sitios y en un tercero no | `run/mod.rs`, `run/after/mod.rs`, `run/after/paths.rs`, `run/analyze.rs` |
| 03 | Lo sugerido vuelve por un `RefCell` oculto y se anota aunque el anexo no entre en la página | `run/mod.rs` (`Paging`), `run/page.rs` |
| 04 | El contrato `unicorn hook <evento> --agent <nombre>` entre Go y Rust no tiene test | `unicorn-cli/src/hook/tests.rs` (nuevo test) |
| 05 | Perfiles de cliente cableados campo por campo en Go y TS | `installer/*.go`, `installer/frontend/src/` |
| 06 | `eprintln!` en el núcleo frente a la regla de logs de AGENTS.md; pasa a `dev_log!` | `sources/store.rs` |

**Fuera de alcance (decidido, no reabrir):**
- `run/after/topic.rs::command_patterns`: lee texto crudo de scripts y pipes con regex. Es otra regla (no hay `Tool::scan` posible sobre un pipe) y evoluciona sola.
- El `thread_local` de `stats/measure.rs` (`note_page`, `note_raw`, `current_fingerprint`): decisión documentada en su encabezado; cambiarlo obligaría a tocar todas las firmas del camino.
- `Paging.after_run`: se mantiene como está (apaga strikes, anexos y memoria corta en la salida de un comando ya corrido); el paso 03 no lo toca.
- El `switch` por tipo de instalación en `registry.go::stillInstalled`, `install.go::pruneDeselected` y `uninstall.go::uninstall`: las políticas de error son distintas (prune corta, uninstall sigue).
- Cualquier refactor de `run/web`, `memory/sessions` o del resto del frontend.

## Decisiones compartidas

- **Continuidad:**
  - `preserve`: la salida que recibe la IA en todos los casos que hoy funcionan, los formatos en disco (`recent.json`, `stats`, base de memoria, `installations.json`, hooks de cada cliente, `unicorn.toml`, `apis.toml`), la línea `unicorn hook <evento> --agent <nombre>` y los textos de la ventana.
  - `replace`: la organización interna de cada regla (una sola fuente por regla). Comportamiento que cambia, solo donde hoy está mal: el patrón de `rg --files`/`-f` (01), el alcance de `-f` en el motor interno (01), lo sugerido que no se mostró (03).
  - Compatibilidad: `breaking-approved` solo para el JSON entre el servicio Go y su propio frontend (`State`, `ApplyRequest`, paso 05), que se compilan juntos; se regeneran los bindings en el mismo paso. `not-applicable` para formatos viejos (AGENTS.md: sin retrocompatibilidad).
- **Patrón de unificación:** una regla, una función, en el módulo que ya es dueño del dato (el parser de la herramienta para el patrón; `Intent` para su configuración; `page` para lo que entró en la página; la tabla `clients` para los perfiles). Los consumidores llaman; no se agregan traits ni interfaces.
- **Criterio de proporción:** si una extracción obliga a abrir más archivos para entender la misma operación, se descarta y se anota en el paso.
- **Borrar antes que acumular:** lo reemplazado (funciones, campos, constantes, comentarios) se borra en el mismo paso.
- **Orden:** 01 → 02 → 03 tocan `run/mod.rs` y van en serie. 04, 05 y 06 son independientes entre sí y de la cadena Rust.

## Aceptación general

- Requeridos, sin errores ni avisos:
  - `cargo fmt --all --check`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo test --workspace`
  - `cd installer && gofmt -l . && go vet ./... && go test ./...`
  - `cd installer/frontend && npm run check && npm run build`
- Bindings: `wails3 generate bindings -ts -i` en el paso 05; el diff de `frontend/bindings` queda solo en `State`, `ClientState` y `ApplyRequest`.
- Greps de cierre (sin resultados fuera de lo indicado en cada paso):
  - `run/mod.rs`: sin `args::values(…"-e"…)` ni `"-pattern"` (01); sin `intent.fill =` (02); sin `RefCell` (03).
  - `installer` (sin bindings): sin `ClaudeProfiles|CodexProfiles|MiniMaxProfiles|profileKind|PROFILE_CLIENTS` (05).
- Prueba manual (la hace el usuario, se reporta como tal): en el Manager compilado, marcar y desmarcar perfiles de Claude Code, Codex y MiniMax Code, aplicar y reabrir; quedan marcados los aplicados.
- **Verificado** (2026-12-09, los seis pasos juntos en el checkout):
  - Rust:
    - `cargo fmt --all --check`: ok;
    - `cargo clippy --workspace --all-targets -- -D warnings`: ok, también con `--features unicorn-core/dev-log`;
    - `cargo test --workspace`: unicorn-core 575, unicorn-cli 33 + 14, integración 1 + 23; todo ok.
  - Go: `gofmt -l .` vacío; `go vet ./...` y `go test -count=1 ./...` ok.
  - Frontend:
    - `npm run check`: 0 errores y 0 avisos;
    - `npm run build`: ok.
  - Bindings: regenerados; cambian solo `ApplyRequest`, `State` y `ClientState`. El diff de `managerservice.ts` ya existía antes.
  - Búsquedas de texto de cierre: el resultado de cada una está en su paso.
- **Prueba en la app:** el usuario la reportó OK el 2026-12-09 («Probado»). No la verifiqué yo.

## Pasos

| Paso | Requiere | Estado |
|---|---|---|
| [01 Rust: el patrón de una búsqueda se lee en un solo lugar](01-patron-unico.md) | — | done |
| [02 Rust: la intención trae su configuración](02-intencion-configurada.md) | 01 | done |
| [03 Rust: la página devuelve lo que mostró y sugirió](03-pagina-explicita.md) | 02 | done |
| [04 Contrato del hook entre Go y Rust con test](04-contrato-hook.md) | — | done |
| [05 Go + TS: perfiles por cliente desde la tabla](05-perfiles-por-cliente.md) | — | done |
| [06 Rust: el aviso de la caché web pasa a `dev_log!`](06-aviso-stderr.md) | — | done |

## Cierre (2026-12-09)

- **Pasos:** los seis hechos; la verificación global está en verde (ver «Aceptación general»). La prueba de perfiles en el Manager la reportó OK el usuario.
- **Docs actualizadas:**
  - `busqueda.md`: patrón escrito (`builtin::written`);
  - `memoria.md`: lo sugerido se anota solo si entró en la página;
  - `hook.md`: test del contrato con el binario;
  - `instalador.md`: perfiles por cliente (`Client.profiles`, `ClientState.profiles`).
  - `index.md`: sin cambios; no hay temas nuevos ni pendientes que agregar.
  - Pasos 02 y 06: `Docs: none`, porque son organización interna o diagnóstico.
- **Desvíos acordados al aplicar** (el detalle está en cada paso):
  - el error de `-f` lo da `search_in` y no `search_spec`, para que el alcance siga valiendo;
  - las regex del test del hook capturan `[^"]+`;
  - `separating_topic` devuelve la intención sin configurar y `by_topic` la configura.
- **Limitaciones:**
  - no se comparó el texto de `unicorn rg` contra `fcba23f`;
  - el resumen del asistente lista los perfiles en el orden de la tabla `clients`.
- **Fuera de este cambio:** el checkout tiene otros archivos modificados que vienen de trabajos anteriores y no son parte de este spec.
