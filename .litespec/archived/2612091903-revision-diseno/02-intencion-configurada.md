# 02 Rust: la intención trae su configuración

Estado: done · Requiere: 01 (los dos tocan `run/mod.rs::local`)

## Resultado

Toda `Intent` que ordena resultados de una consulta o de un comando ya corrido se arma con la configuración del proyecto en un solo paso. Ya no se asignan campos a mano después de construirla. La salida no cambia.

## Hallazgos (árbol del 2026-12-09)

- **`run/mod.rs::local`** (326-337): `Intent::new(&patterns(…), words, weight)` y, diez líneas después, `intent.fill = config.output.max_candidates;` e `intent.search = config.search.clone();`. En el medio está `set_exact`, así que quien lee no ve de un vistazo que la intención termina configurada.
- **`run/after/mod.rs::hits_intent`** (402-406): las mismas dos asignaciones copiadas.
- **`run/after/paths.rs::separating_topic`** (75-93): `Intent::new(patterns, topic, &[])` **sin** configuración. Lo usan `by_topic` (63), que llaman `after/mod.rs::ranked_paths` (195) y `paths.rs::paths_page` (39). Los dos tienen `config` a mano (`job.config`, parámetro `config`).
- Hoy no hay error visible: `analyze::rank_paths` (668) no lee `intent.search` ni `intent.fill`. Pero si `[search]` empieza a influir en el orden de rutas (por ejemplo `noise_weight` en `rank_paths`), el camino del hook usaría los valores por defecto sin aviso.
- **Cambio que hoy obliga a tocar todo junto:** un campo nuevo de `Intent` que sale de `unicorn.toml` exige editar `local` y `hits_intent`, y recordar el tercer sitio que hoy no configura.

## Decisiones

- **Nuevo en `run/analyze.rs`:** `impl Intent { pub fn configured(mut self, config: &Config) -> Self }`. Asigna `fill` desde `config.output.max_candidates` y `search` desde `config.search`. Es el único lugar que copia configuración a la intención.
- No se cambia la firma de `Intent::new`. La usan unos 10 tests que no necesitan configuración (`analyze.rs`, `related.rs`, `after/tests.rs`), y con un parámetro más todos tendrían que fabricar un `Config`.
- `local`: `Intent::new(…).configured(config)` en la misma expresión, antes de `set_exact`.
- `hits_intent` desaparece. Sus dos llamadas (`ranked_paths`, `hits_page`) pasan a `Intent::new(patterns, &[], &[]).configured(config)`. Si se lee mejor con una función de una línea, se conserva con ese cuerpo.
- `separating_topic` y `by_topic` reciben `config: &Config` y devuelven la intención configurada.

## Tareas

- [x] `analyze.rs`: `Intent::configured` (nuevo) con un comentario que explique por qué existe: es el único punto que pasa `unicorn.toml` a la intención.
- [x] `run/mod.rs::local`: usar `configured`; borrar las dos asignaciones.
- [x] `after/mod.rs`: borrar `hits_intent` o dejarla en una línea; ajustar `ranked_paths` y `hits_page`.
- [x] `after/paths.rs`: `by_topic(paths, patterns, topic, config)` y `separating_topic(…, config)`; ajustar `paths_page` y `ranked_paths`.
- [x] Docs: ninguna obligatoria. `busqueda.md:17` nombra `Intent::new` por los globs y sigue siendo cierto.

## Aceptación

- Requerido: `cargo test -p unicorn-core run::` sin cambios en las expectativas (en especial `after/tests.rs`, `analyze.rs` y `related.rs`).
- Grep de cierre: `grep -rn "intent.fill =\|\.search = config.search" crates/unicorn-core/src` sin resultados fuera de `analyze.rs`.
- Grep de cierre: ningún `Intent::new(` en código de producción de `run/` sin `.configured(` en la misma expresión. Excepción permitida, si aparece una, anotada acá con su motivo.
- Test nuevo (chico): en `analyze.rs`, `Intent::new(…).configured(&cfg)` con `cfg.output.max_candidates = 7` y `cfg.search.omit_unrelated_from = 5` deja `fill == 7` y `search.omit_unrelated_from == 5`.

## Resultado de checks

- Hecho el 2026-12-09:
  - `cargo test -p unicorn-core run::`: 131 ok, con el test nuevo `the_configured_intent_carries_the_project_settings`.
  - Clippy: en la verificación global.
- `hits_intent` se borró. Sus dos llamadas usan `Intent::new(…).configured(config)`.
- **Grep:** `intent.fill =` y `.search = config.search` solo quedan en `analyze.rs::configured`.
- **Excepción anotada:** `after/paths.rs::separating_topic` sigue con `Intent::new` sin configurar, porque devuelve la intención a `by_topic`, que la configura en la línea siguiente. Moverlo adentro obligaría a pasar `config` a una función que solo decide si el tema separa.

Docs: none. Es organización interna; `busqueda.md` sigue siendo correcto.
