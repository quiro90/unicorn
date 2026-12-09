# 02 · CLI y hook instrumentados

Estado: **done**. Requiere: 01 (`devlog::init`, `dev_log!`, `devlog::FEATURES`).

## Resultado

Con `dev-log`, cada proceso `unicorn` deja su recorrido completo. En el hook se ve qué evento llegó, qué se decidió y por qué, qué se respondió y cuánto tardó lo posterior. Con esto se diagnostica el aviso «no usable answer» de Claude Code: cuelgue, panic, salida vacía o lentitud.

## Puntos de registro

- **Proceso** (`crates/unicorn-cli/src/main.rs` `main`): `start` {argv, cwd, exe, versión, `FEATURES`}; `end` {código de salida, ms}; `error` {mensaje} cuando `run_own` o `execute_measured` fallan (sale con 2). `proc` es `hook <evento>`, el comando conocido (`rg`, `cat`…) o el subcomando propio (`stats`, `engine`…).
- **Comando** (área `run`, después de `execute_measured`): los campos de `stats::Sample` (kind, ms, files, chars_out, raw_chars, cache_hit/miss), sin cronómetro nuevo. Después, `recorded` con los ms de `stats::record` y `memory::record`.
- **Hook** (`crates/unicorn-cli/src/hook.rs`, solo en `hook::main`):
  - `input` {bytes, error de lectura, si el JSON parseó}.
  - `event` {hook, agente, `tool_name`, `tool_input` completo}.
  - `decision` {tipo: `pass` | `deny` | `rewrite` | `context`, motivo si es `pass`, comando reescrito o motivo del deny}.
  - `output` {bytes escritos, error de escritura}.
  - `after` {ms de `memory::record_tool` en `pre-tool`; de `run::after::reduce` y `stats::record_reduced` en `post-tool`; de `session_memory_line` en `session-start`}.

## Decisiones locales

- **Decisión tipada:** `respond_to` y `pre_tool` devuelven un tipo nuevo (`Decision`), con `Answer(Value)` o `Pass(motivo)`. Motivos: agente desconocido, evento desconocido, sin evento JSON, herramienta que no es de shell, comando no reescribible, Copilot sin `pre-tool`. La salida al agente no cambia: con `Pass` sigue sin imprimir nada. `post_tool_main` sigue la misma forma para sus motivos (sin agente, no es un comando terminado, nada que reducir).
- La impresión de la respuesta pasa por una función que devuelve si se pudo escribir: hoy `println!` haría panic si stdout está cerrado. Así se registra el error y el proceso sigue terminando bien, como promete `hook::main`.
- `--version` agrega `+dev-log` / `+dev-pace` cuando `devlog::FEATURES` no está vacío, para saber qué binario está instalado.

## Tareas

- [x] `main.rs`: `devlog::init` con la etiqueta, y los eventos `start`, `end`, `error`, `run` y `recorded`.
- [x] `hook.rs`: `Decision` con motivos, registro único en `hook::main`, escritura de stdout sin panic.
- [x] Versión con sufijo de features.
- [x] Tests: los de `hook.rs` existentes siguen pasando sin cambiar el JSON esperado. Tests nuevos de los motivos de `Pass`. Test de CLI (`crates/unicorn-cli/tests/cli.rs`, con `UNICORN_HOME`, `#[cfg(feature = "dev-log")]`): un `hook pre-tool` deja `start`→`input`→`event`→`decision`→`output`→`after`→`end`. Test sin feature: no se crea `logs/`.
- [x] Docs: `.litespec/docs/hook.md` (qué registra el hook con `dev-log` y cómo leerlo).

## Aceptación

- Requeridos: `cargo test --workspace`, sin y con `--features dev-log`; clippy en las dos variantes.
- Manual (usuario): instalar un binario `--debug`, trabajar hasta que aparezca el aviso y buscar en `dev.jsonl` el `pid` cuyo `end` falta o tarda.

## Resultados

- `main.rs`: `devlog::init` con `process_label` (`hook <evento>`, `memory <x>`, `admin <x>` o el comando); `start`, `end` (código), `error`; `run done` (el `stats::Sample` entero, `Serialize` solo con `dev-log`) y `run recorded` (ms de `stats::record` + `memory::record`). `run()` devuelve el código (`u8`). `--version` con `+dev-log`/`+dev-pace` vía `Cli::command().version(...)`.
- `hook.rs`: `type Decision = Result<Value, Pass>` y `enum Pass` (12 motivos); `answer()` es el único que registra la decisión y escribe stdout (sin panic); `answer_kind`; `input` con el evento en `payload` (el campo `event` es común). `post_tool_main` registra `reduce` y `after`. El registro está en `answer`, no en `hook::main`: lo usan los dos caminos (`pre-tool`/`session-start` y `post-tool`).
- Tests: `each_silence_has_its_reason`, `answers_are_named_by_kind` (unitarios). En `tests/cli.rs`, `Home::hook` reemplaza las dos funciones que lanzaban el hook (ahora siempre con `UNICORN_HOME`; antes `hook()` usaba la carpeta real), y se suman `with_dev_log_the_hook_leaves_its_whole_path`, `with_dev_log_the_version_says_so` y `without_dev_log_nothing_is_logged`.
- `cargo test -p unicorn-cli`: 32 + 14 ok; con `--features dev-log`: 32 + 15 ok. Clippy del workspace sin y con `unicorn-cli/dev-log`: ok.

Docs: hook.md — `Decision`/`Pass` y `hook::answer` como único punto de respuesta; sección «Diagnóstico con `dev-log`» con la secuencia `start → input → decision → output → after → end` (un `pid` sin `end` = cuelgue o corte).
