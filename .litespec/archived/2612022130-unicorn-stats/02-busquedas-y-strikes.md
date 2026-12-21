# 02 Búsquedas, intentos y strikes por similitud

**Estado:** done (2026-12-02).

**Resultado:** las stats cuentan búsquedas e intentos (promedio, mínimo, máximo), y los strikes van por proyecto y solo suman entre consultas parecidas.

## Contrato

- **Huella de palabras:** hasta 8 hashes (`u32`) de las raíces de `--words`/patrón, con `run/analyze.rs::tokens_and_roots`. Nunca el texto.
- **Parecida:** comparte al menos la mitad de las raíces de la consulta nueva con la anterior del mismo proyecto, y llega dentro de `strikes::RESET_AFTER` (10 minutos). Sin palabras para comparar (por ejemplo `find` sin `--words`), cuenta como búsqueda nueva.
- **Stats:** parecida → `tries_cur += 1`; si no, se cierra la búsqueda anterior (`tries_min`/`tries_max`), `searches += 1` y `tries_cur = 1`. Promedio = `queries / searches`. Los tokens evitados (paso 01) se suman solo en la primera consulta de cada búsqueda.
- **Strikes** (`run/strikes.rs`):
  - Clave: raíz de proyecto (`stats::project_root`), no la carpeta de trabajo.
  - Una vacía o débil suma solo si es parecida a la anterior; si no, la cuenta de ese tipo arranca en 1.
  - Sin cambios: topes 2/3, un acierto reinicia, nunca bloquea, mismo texto `STOP:` y `TRY:`.
  - La huella anterior se guarda en `strikes.json` (ya se lee y escribe en cada llamada); stats la toma de ahí para no leerla dos veces.

## Tareas

- [x] Huella y comparación (`stats.rs` o `run/words.rs`).
- [x] Búsquedas e intentos en stats.
- [x] `strikes.rs`: clave por raíz de proyecto y suma solo si es parecida.
- [x] Tests: 3 consultas parecidas = 1 búsqueda con 3 intentos; una distinta abre otra; dos vacías **distintas** no llegan al `STOP`; dos vacías parecidas sí; subcarpetas del mismo proyecto comparten cuenta (`stats::tests::subfolders_share_the_project_root`).

## Aceptación

- `strikes_count_reset_and_expire` sigue pasando (ajustado a consultas parecidas).
- `cargo test -p unicorn-core run::` en verde.

## Hecho

- `stats::fingerprint` (hasta 8 hashes `xxh3` truncados a `u32` de las raíces, ordenados: una reformulación comparte los más chicos) y `stats::similar`. La huella sale de `--words`, `--weight` y lo que no es flag ni ruta existente (`run::query_fingerprint`).
- Strikes: clave = `stats::key(project_root)`; la huella va en `strikes.json` (`Count.words`); una vacía o débil que no se parece a la anterior reinicia la cuenta.
- **Ajustes al contrato:** dos consultas sin palabras cuentan como parecidas **para los strikes** (así `find` sin `--words` sigue llegando al `STOP` como antes); para las stats, sin palabras es búsqueda nueva. Stats guarda su propia huella anterior (`last_words`) en vez de leerla de `strikes.json`: `stats.json` ya se lee al registrar y `strikes.json` borra la entrada con cada acierto.
- Tests: `strikes::tests::only_similar_searches_add_up`, `stats::tests::queries_add_up_and_similar_ones_are_tries_of_one_search`.
