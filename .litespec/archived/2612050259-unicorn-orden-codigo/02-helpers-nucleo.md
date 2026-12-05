# 02 · Helpers compartidos en el núcleo

**Resultado:** cada helper repetido existe una vez, en el módulo de más abajo que lo necesita, y los módulos generales ya no dependen de `run/`. La salida no cambia.

## Tareas

**Dependencias invertidas**
- [x] `fold` y sus auxiliares (`is_hangul_jamo`, `has_accent_marks`, `is_arabic_vowel_mark`; `run/words.rs:13-70`) → `tokenize.rs`. Se va el re-export `run::fold` (`run/mod.rs:40`); `distill/*`, `stats.rs` y `memory/sessions/*` importan de `tokenize`. En `memory/sessions/` solo cambia la línea `use` (única excepción al límite del spec, para que compile).
- [x] Nuevo `tokenize::fold_tokens(text)` = `tokenize(&fold(text))`; reemplaza `run/analyze.rs:108,213,482`, `run/mod.rs:236`, `online.rs:200,573`, `stats.rs:208`, `distill/clean.rs:74`, `distill/mod.rs:206`, `distill/text.rs:48` (no `topics.rs`).
- [x] `is_code` y `CODE_EXTS` (`run/analyze.rs:28-47`) → `chunk.rs`, junto a `is_markdown`; usuarios `retrieve.rs:774`, `neural.rs:55`.

**Duplicaciones**
- [x] PowerShell: `real::powershell()` (`real.rs:52`) y nuevo `ps_args(cmd)` (`-NoProfile -NonInteractive -Command`) a `exec.rs` (junto a `ps_quote`); usan `real.rs:334`, `online.rs:58-69`, `online.rs:736-750`.
- [x] `tokens::clip(s, max)` con `char_indices().nth` y `…`: reemplaza `page.rs:19`, `context.rs:213-216`, `online.rs:237-241`. Los cortes sin `…` (`online.rs:548`, `related.rs:410`) quedan como están si cambiaría la salida.
- [x] `semantic::dot` → `pub(crate)`; lo usa `distill/rank.rs:9`. En `score_texts` (`semantic.rs:255-276`) no recalcular `norm` de vectores ya normalizados (mismo resultado numérico: comprobar con test).
- [x] Un solo `remove_db` de SQLite (el de `index/schema.rs:156`, con sufijos y `Result`) en `pub(crate)`; lo usan `memory/store.rs:147`, `memory/eval.rs:65,92` y, tras el paso 03, el CLI.
- [x] Tiempo: un `walk::unix_now()` y un helper mtime→segundos junto a `walk::mtime_nanos`; reemplazan `memory/mod.rs:133`, `index/write.rs:198`, `stats.rs:171`, `run/strikes.rs:51`, `sources/store.rs:70`, `engine.rs:202-206`, `neural.rs:222-225`, `memory/explore.rs:228`.
- [x] `sources/rank.rs::order_by_score` reutilizado en `merge.rs:79`, `distill/mod.rs:307,413`, `run/analyze.rs:649`; colapso de espacios en un helper (`extract.rs:258`, `web/util.rs:63`, `distill/mod.rs:233`); `plural` único (`page.rs:57`, `run/mod.rs:590`, variantes `page.rs:371`, `run/mod.rs:527`, `related.rs:401`).
- [x] `render.rs`: `push_notices` y `push_omitted` compartidos por `render_compact` y `render_lean` (186-232 / 259-298).
- [x] `run/web/online.rs`: `page_foot` común (325-329 y 534-538); `url_file_name` común con `run/web/mod.rs:80`.
- [x] `run/web/json.rs::json_fields` junto a `sources/web/reader.rs::json_lines` (mismo formato, escrito y leído); de paso se va el alias `let terms = words;` y `fold(key)` se calcula una vez.
- [x] Claves y auth de fuentes: `Auth::apply` y `keys::configured_key(config, keys, name, default_id)` para `answers.rs:22-37, 313-321, 385-386` y `web/mod.rs:144-151, 220-226, 321-322`.
- [x] `sources/web/reader.rs`: `read_stack_exchange` usa `document()` (134-144); `super::util::plain`; un solo `impl WebReader`.
- [x] `engine.rs:62-85`: `ModelName` sale; `neural::Model` deriva `Serialize/Deserialize` con `rename_all = "snake_case"` (mismo formato `"code"`/`"text"`; test de ida y vuelta). `let _ = xxh3_64;` (126) → ruta completa dentro del `cfg(windows)`.
- [x] `memory`: `explore::touched(turn, root)` para `explore.rs:197-204` y `memory/eval.rs:103-110`; una constante para `MAX_FILES_PER_TURN`/`MAX_FILES_TOGETHER` (ambas 20); `explore.rs:101` `BTreeMap<_, ()>` → `BTreeSet`; lista de herramientas de búsqueda en `const` (`history.rs:298,312`, sin tocar el lector).
- [x] `eval.rs:55-69` `canonical` sobre `walk::normalize`.

## Aceptación

- Requerido: línea base igual; fmt, clippy, tests; `rg "crate::run::(fold|is_code)" crates` sin resultados; cada helper listado tiene una sola definición (`rg "fn (clip|plural|powershell|unix_now|remove_db)\b"`).
- Tests nuevos: `clip` (ASCII, multibyte, justo en el límite), `fold_tokens`, ida y vuelta de `Model` en JSON.

## Resultado

Estado: **done** (2026-12-05).

- Hecho:
  - `tokenize::{fold, fold_tokens, squeeze}`; `run::fold` ya no existe.
  - `chunk::is_code`.
  - `exec::{powershell, ps_args}`.
  - `tokens::clip`.
  - `semantic::dot` (en `distill::rank` queda con el alias `cosine`).
  - `index::remove_db` para el índice y la memoria; ahora también borra `-journal`.
  - `memory::forget_all` (adelantado del paso 03 porque el CLI usaba el `remove_db` viejo).
  - `walk::unix_now`.
  - `fuse::sort_by_score`.
  - `page::plural`.
  - `render::{push_notices, push_try, push_omitted}`.
  - `online::page_foot` y `web::url_file_name`.
  - `sources/web/json.rs` con `json_lines` y `json_fields` (se borró `run/web/json.rs`).
  - `keys::Auth` con `key()` y `apply()`, compartida por las fuentes web y las API de respuestas; se fue el re-export `resolve_key`.
  - `read_stack_exchange` arma el documento con `document()`.
  - `neural::Model` con serde: se fue `ModelName`.
  - `memory::store::MAX_FILES_TOGETHER`, `explore::touched`, `BTreeSet` y `history::SEARCH_TOOLS`.
  - `eval::canonical` sobre `walk::normalize`.
- No se hizo:
  - El recálculo de normas en `semantic::score_texts`: dividir antes o después cambia los últimos bits del `f32` y puede cambiar empates.
  - El helper de mtime en `neural.rs` y `explore::modified`: uno propaga el error con `?` y el otro devuelve segundos, así que no son la misma función.
  - Juntar los dos bloques `impl WebReader`: solo movía código.
- Checks: fmt, clippy `-D warnings` y `cargo test --workspace` (385 + 18 + 17 + 8) ok. Tests nuevos: `clip_counts_characters`, `fold_tokens_folds_before_splitting` y `models_travel_as_snake_case_names`. Línea base `IGUAL`.

Docs: busqueda/cli: `fold` vive en `tokenize`, `is_code` en `chunk` y el JSON de una API en `sources/web/json.rs`. fuentes: la key se resuelve con `keys::Auth::key` (id de `[web.keys]` o el de por defecto, después `keys::resolve`).
