# 01 Normalización Unicode

**Estado:** done (2026-12-04).

**Resultado:** el texto y la consulta se comparan con la misma forma normalizada en cualquier escritura: `ＡＰＩ` coincide con `api`, `Ärger` con `arger` y el árabe con o sin harakat. El español queda igual que hoy (`sesión` = `sesion`).

## Contrato

- **Hoy:** `run/words.rs::fold` pasa a minúsculas y quita acentos con una tabla a mano. La usan `distill` (`mod.rs:191`, `clean.rs:68`, `text.rs:48`) y `run/analyze.rs`.
- **Nuevo `fold`:** NFKC (ancho completo, ligaduras) → minúsculas → quitar marcas combinantes **solo** sobre bases latinas, griegas y cirílicas, más los harakat árabes (U+064B–U+065F, U+0670) → NFC. Se usan `unicode-normalization-alignments` (misma API que `unicode-normalization`) y `unicode_categories`, que ya venían con `tokenizers`: cero código nuevo en el binario y sin descargas.
- **Restricción importante:** no quitar marcas en general. El dakuten japonés (U+3099, U+309A) cambia la palabra (`が` → `か`) y las marcas vocálicas del devanagari, tailandés y otras escrituras índicas son parte de la letra. El hangul se descompone en jamo con NFD, por eso se recompone con NFC al final.
- **Dónde más:** usar `fold` también donde hoy se compara en minúsculas sin quitar acentos, si eso hace que un término no coincida consigo mismo (revisar `retrieve.rs` y `index/write.rs`: los tokens del índice y los de la consulta tienen que pasar por la misma forma).

## Tareas

- [x] `fold` nuevo con la restricción de escrituras y tests: `ＡＰＩ`→`api`, `Ärger`→`arger`, `sesión`→`sesion`, `が` se mantiene, `सेटिंग` se mantiene, hangul se mantiene, árabe con harakat igual a sin harakat.
- [x] ~~Unificar la forma normalizada entre el índice y la consulta~~: se descartó. `retrieve.rs` arma el regex de candidatos con los tokens de la consulta sobre el texto crudo. Si se normalizan los tokens de la consulta, `sesion` dejaría de encontrar `sesión` en el contenido. Hoy el índice y `retrieve` comparan en minúsculas sin quitar acentos, y `run/analyze.rs` y `distill` usan `fold`. Queda como está.
- [x] Medir con `bench/multilingue` y `bench/blink` contra la base.

## Aceptación

- Tests de `fold` en verde. Los tests actuales en verde.
- `bench/blink` sin retroceso; si en el corpus no mejora nada, igual queda porque es condición de las variantes del paso 03 (comparación consistente entre índice y consulta).

## Evidencia

- `cargo test -p unicorn-core --lib words::` (5 ok, incluido `fold_compares_any_script`).
- `bench/multilingue --label s12` (con el paso 02) contra `A-full`: mismos resultados por consulta y por página. `bench/blink --label multilingue-12` igual que la base.
- Tiempo: la primera versión (NFKD y NFC sobre todo el texto) hacía las consultas entre 15 y 25 % más lentas, porque una línea con un solo carácter no ASCII pasaba por la normalización completa. La segunda (ASCII directo, NFKD por carácter y NFC solo si quedaron marcas o jamo) quedó dentro del ruido: 10,9–11,0 s contra 10,1–11,3 s de A en dos corridas alternadas.

Docs: busqueda.md: `fold` normaliza en cualquier escritura (NFKC, acentos solo en latín, griego y cirílico, árabe sin harakat ni variantes de alef) con las crates de `tokenizers`; el índice y `retrieve` siguen sin `fold` porque el regex de candidatos corre sobre el texto crudo.
