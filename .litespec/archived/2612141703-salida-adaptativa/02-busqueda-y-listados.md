# 02 — Búsqueda local, listados y `post-tool` adaptativos

## Objetivo

Aplicar el presupuesto proporcional de `budget.rs`, el freno de relevancia y la guarda `salida ≤ original` a las búsquedas locales (`rg`, `grep`, `git grep`, `Select-String`, `findstr`), los listados (`find`, `ls`, `fd`, `tree`, `Get-ChildItem`, `rg --files`, `-l`, `-c`) y el hook `post-tool` (`run/after/`), eliminando lógica duplicada entre ambos caminos.

## Cambios

### 1. Búsquedas locales (`run/mod.rs`, `run/page.rs`, `run/analyze.rs`)

- **Sin `--words` ni `--weight`:**
  - Unicorn no recorta por relevancia: reordena los resultados por puntaje/pesos existentes (`test_weight`, `noise_weight`, `docs_weight`) y entrega las líneas reordenadas.
  - Si la salida cruda supera `output.max_tokens`, frena en `max_tokens` (techo de seguridad indicativo, corte limpio por línea/bloque) avisando `-- N more matches…`.
- **Con `--words` o `--weight`:**
  - `raw_tokens <= output.min_tokens`: reordena sin recorte porcentual; si armar extractos agranda respecto al original, `budget::keep_if_smaller` devuelve las líneas originales reordenadas.
  - `raw_tokens > output.min_tokens`: calcula techos máximos `high_tokens` (`search_high_percent`) y `rest_tokens` (`search_rest_percent`), acotados entre `min_tokens` y `max_tokens`.
  - **Freno de relevancia (evitar relleno):**
    - En etapa alta (`high_relevance`): aplica un corte relativo al mejor puntaje (`KNEE`, ej. 35 % del mejor) además de `max_candidates`, de modo que si solo unos pocos bloques son relevantes no rellena hasta el techo.
    - En etapa baja (`-- low relevance:`): incluye únicamente coincidencias que superen un umbral mínimo de relación/puntaje (no vuelca toda la cola restante solo porque sobra techo).
  - **Guarda universal (`budget::keep_if_smaller`):** si la salida final con extractos, anexos y notas pesa más que el original crudo (`Found::raw_chars`), se descarta el formato expandido y se entrega la salida original reordenada (acotada por `max_tokens` si excede el techo de seguridad).

### 2. Listados (`run/page.rs::paths`, helper compartido de agrupación)

- Extraer la agrupación de rutas por carpeta desde `run/after/paths.rs` a un módulo compartido (ej. `run/group_paths.rs`) para que tanto `run/page.rs` como `run/after/` usen exactamente la misma implementación (sin duplicación).
- **Sin `--words` ni `--weight`:**
  - Si `raw_tokens <= output.max_tokens`: entrega el listado completo (reordenado por pesos/memoria corta si aplica).
  - Si `raw_tokens > output.max_tokens`: agrupa por carpeta dentro de `max_tokens` para mostrar la estructura completa en lugar de cortar ciegamente a mitad de árbol.
- **Con `--words` o `--weight`:**
  - Descarta rutas ajenas (`omit_unrelated_from`), ordena por relevancia.
  - Si `raw_tokens <= output.min_tokens`: entrega todo lo relacionado sin recorte porcentual.
  - Si `raw_tokens > output.min_tokens`: aplica techo `budget::Proportional::ceiling(raw_tokens, list_percent, min_tokens, max_tokens)`.
  - Aplica `budget::keep_if_smaller` frente al listado crudo.

### 3. Hook `post-tool` (`run/after/mod.rs`, `run/after/paths.rs`)

- Eliminar `after_budget` y `massive_budget`.
- Usar `budget.rs` directamente:
  - Si `tokens_before <= output.min_tokens`: solo reordena (`Level::Reordered`), sin recortar.
  - Si `tokens_before > output.min_tokens`: achica usando los mismos techos proporcionales (`search_high_percent` + `search_rest_percent` para coincidencias; `list_percent` / agrupación compartida para rutas) acotados por `output.max_tokens`.
  - Conserva la guarda existente de nunca devolver una salida más pesada que `stdout` original (ahora delegada a `budget::keep_if_smaller`).
- Salida directa (`page::direct` para escrituras/envíos): usa `output.max_tokens` como techo de seguridad indicativo (en vez de `total_tokens = 1000`).

## Criterios de aceptación

1. Búsqueda con `--words` de 400 tokens crudos: se reordena sin recortar; si los extractos engordan la salida sobre el crudo, devuelve el crudo reordenado.
2. Búsqueda con `--words` de 8.000 tokens crudos donde 2.500 son relevantes: entrega los ~2.500 relevantes sin estrangular a 700; si solo 300 son relevantes, frena en ~300 y no rellena `-- low relevance:` con basura.
3. Búsqueda de 150.000 tokens crudos: respeta el techo de seguridad `max_tokens`.
4. Listado `find` sin `--words` de 2.000 tokens: sale entero (sin cortarse en 930); listado de 15.000 tokens sin `--words`: agrupa por carpeta dentro de `max_tokens`.
5. `post-tool` usa `budget.rs` y la misma agrupación de rutas que `page.rs`, sin código duplicado.
6. Todos los tests de `run/` y `hook/` pasan en verde.
