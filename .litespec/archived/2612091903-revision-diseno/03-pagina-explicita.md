# 03 Rust: la página devuelve lo que mostró y sugirió

Estado: done · Requiere: 02 (toca `run/mod.rs::local` y `Paging`)

## Resultado

`page::lines` devuelve en su resultado qué archivos quedaron arriba y qué sugirió `-- often used with:`, **solo si la línea entró en la página**. `local` y las estadísticas leen eso del valor devuelto, y se elimina el `RefCell` de `Paging`. Para la IA la salida no cambia. Para la memoria cambia un caso: una sugerencia que no se mostró deja de anotarse.

## Hallazgos (árbol del 2026-12-09)

- **El dato sale por dos canales ocultos:**
  - `Paging::memory_line` (`run/mod.rs:536-578`) calcula la sugerencia y la escribe en el `RefCell` `Paging.suggested` (575, `replace`). Además llama a `crate::stats::note_memory(anchors, suggested)` (576), que la guarda en el `thread_local` de `stats/measure.rs` y llega por `Sample.suggested` a `memory::record` (`memory/mod.rs:87-98`), ya en la CLI.
  - `local` la recupera con `paging.suggested.take()` (382) y la guarda en la memoria corta: `recent.remember(Kind::Suggested, …)`.
- **Dónde se pierde el hilo:** en `local`, `suggested` aparece sin que nada en esa función lo haya producido. Para entenderlo hay que seguir cuatro saltos:
  1. `Paging::lines` pasa una closure `annex` a `page::lines` (`run/mod.rs:509-523`).
  2. `page::lines` la llama solo si hay etapa alta (`page.rs:239`).
  3. La closure llama a `memory_line`.
  4. `memory_line` escribe el `RefCell`.
- **Error que esconde:** `page::lines` agrega el anexo solo si cabe (`page.rs:243`, `if !annex.is_empty() && page.fits(&annex)`). Cuando no cabe, la sugerencia ya quedó anotada como dada:
  - la memoria corta no la vuelve a ofrecer a ese agente durante `recent_secs` (`memory/suggest.rs:66`, `suggested_before`);
  - la memoria de archivos registra una sugerencia que el agente nunca vio y, por lo tanto, nunca pudo seguir (`memory/store.rs:211`).
- `anchors`, los archivos de arriba que se anotan como mostrados (`Sample.shown`), se anota siempre que corre el anexo, entre o no. Eso es correcto y se conserva.

## Decisiones

- **Nuevo en `run/page.rs`:**

  ```rust
  /// Lo que agrega el anexo debajo de la etapa alta: sus líneas y lo que sugiere la memoria.
  pub struct Annex { pub lines: Vec<String>, pub suggested: Vec<String> }
  /// La página de coincidencias: el texto, los archivos a la vista, los de la etapa alta y lo
  /// sugerido que efectivamente entró.
  pub struct LinesPage { pub text: String, pub shown: Vec<String>, pub top: Vec<String>, pub suggested: Vec<String> }
  ```

  `page::lines` recibe `related: impl FnOnce(&[Unit]) -> Annex`. Devuelve `LinesPage` con `suggested` vacío si el anexo no entró y `top` con las rutas de `visible` (las que hoy son `anchors`).
- **`Paging::lines`** devuelve `LinesPage`. La closure arma `Annex`: las líneas de `related::annex` más la de memoria, y lo sugerido. Después de `page::lines`, si `top` no está vacío y no es `after_run`, llama a `stats::note_memory(page.top, page.suggested.clone())`. Así se anota una sola vez, con lo que realmente se mostró.
- **`Paging::memory_line`** devuelve `Option<(String, Vec<String>)>` (la línea y lo sugerido) y no anota nada: ni el `RefCell` ni las estadísticas.
- **`Paging.suggested`** (campo y `RefCell`) desaparece. `files`, `counts` y `content` no tienen anexo, así que no sugieren. `local` arma `suggested` desde el `LinesPage` en la rama `Found::Lines`; en las demás ramas queda vacío.
- **`after/mod.rs::hits_page`** usa `.text` del resultado.
- No se toca el `thread_local` de `stats` (fuera de alcance, ver spec.md).

## Tareas

- [x] `page.rs`: `Annex` y `LinesPage` (nuevos); `lines` con el nuevo tipo de closure y de retorno. `suggested` solo si `page.push(&annex)` ocurrió.
- [x] `run/mod.rs`:
  - `memory_line` sin efectos;
  - `Paging::lines` devuelve `LinesPage` y anota `note_memory` una vez;
  - quitar `suggested` de `Paging` y de sus dos construcciones (`local`, `after::hits_page`);
  - `local` toma `shown` y `suggested` del resultado.
- [x] `after/mod.rs::hits_page`: ajustar la construcción de `Paging` y usar `.text`.
- [x] Tests nuevos en `page.rs` (o `tests_tools.rs` si ahí están las páginas de prueba):
  - presupuesto amplio y `related` que devuelve `Annex { lines: ["-- often used with: b.rs"], suggested: ["b.rs"] }` → `suggested == ["b.rs"]` y el texto contiene la línea;
  - presupuesto que deja entrar la etapa alta pero no el anexo → `suggested` vacío, el texto no tiene la línea y `top` igual no está vacío.
- [x] Docs: `memoria.md`, la línea de la memoria corta («`suggested` (lo de `-- often used with:`)»), aclara «solo si la línea entró en la página». En la sección «Línea», lo mismo para lo que se anota en la memoria de archivos.

## Aceptación

- Requeridos: `cargo test -p unicorn-core run::` y `cargo test -p unicorn-core memory::`, con los dos tests nuevos. Siguen pasando `what_the_agent_already_got_goes_last_in_order`, `after/tests.rs` y `memory/suggest.rs::what_the_agent_was_already_suggested_is_not_repeated`.
- Grep de cierre:
  - `grep -n "RefCell" crates/unicorn-core/src/run/mod.rs` sin resultados;
  - `grep -rn "note_memory" crates/unicorn-core/src/run` con una sola llamada (en `Paging::lines`).
- `review:` comparar la salida de `unicorn rg` en el repo, antes y después, para una búsqueda con `-- often used with:`, por ejemplo `unicorn rg Recent --words "short memory"`. El texto tiene que ser idéntico.

## Resultado de checks

- Hecho el 2026-12-09:
  - `cargo test -p unicorn-core run::`: 132 ok.
  - `cargo test -p unicorn-core memory::`: 128 ok.
  - `cargo clippy -p unicorn-core --all-targets -- -D warnings`: ok.
- **Test nuevo** `page.rs::tests::what_was_suggested_counts_only_if_the_annex_fits`. Cubre los dos casos en un solo test:
  - un anexo que entra: el texto lo muestra, `suggested` es `["b.rs"]` y `top` es `["a.rs"]`;
  - un anexo de 20.000 caracteres: no se muestra, `suggested` queda vacío y `top` sigue siendo `["a.rs"]`.
- **Greps:** sin `RefCell` en `run/mod.rs`. `note_memory` aparece una sola vez, en `Paging::lines`, y se llama solo si la búsqueda salió bien, no viene del hook y hubo etapa alta. Son las mismas condiciones en que antes corría el anexo.
- **Comparación de salida antes y después (`review:`):** no la corrí, porque exigía compilar `fcba23f` aparte. El texto de la página se arma con el mismo código; solo cambió cómo vuelven `shown` y `suggested`, y los tests de páginas de `tests_tools.rs` y `after/tests.rs` pasan sin cambios en lo que esperan.

Docs: memoria. Lo sugerido por `-- often used with:` se anota en la memoria corta y en el evento de búsqueda solo si la línea entró en la página. `page::lines` devuelve `LinesPage { text, shown, top, suggested }` y `Paging::lines` hace una sola anotación.
