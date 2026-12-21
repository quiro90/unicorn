# 01 — Configuración nueva y módulo único `budget.rs`

## Objetivo

Definir la nueva configuración en `unicorn.toml` (sin retrocompatibilidad ni claves legacy) y centralizar toda la lógica de cálculo de presupuestos, techos indicativos y la invariante `salida ≤ original` en un único módulo `crates/unicorn-core/src/budget.rs`.

## Cambios

### 1. Nuevo módulo `crates/unicorn-core/src/budget.rs`

Única fuente de verdad para decisiones de tamaño en todo `unicorn-core`:

- **`Proportional`** (para búsqueda general, listados y `post-tool`):
  - `pub fn ceiling(raw_tokens: usize, pct: usize, min_tokens: usize, max_tokens: usize) -> Option<usize>`:
    - Si `raw_tokens <= min_tokens` → `None` (no recortar por porcentaje; solo reordenar).
    - Si `raw_tokens > min_tokens` → `Some(((raw_tokens * pct) / 100).clamp(min_tokens, max_tokens).min(raw_tokens))`.
  - Garantiza monotonicidad: una entrada de 700 tokens nunca recibe un techo menor que `min_tokens` (600), y nunca exige rellenar si lo relevante es menor.
- **`SearchBudgets`** (estructura de salida para búsquedas en 2 etapas):
  - `high_tokens`: techo de alta relevancia (`search_high_percent`).
  - `rest_tokens`: techo de etapa baja (`search_rest_percent`).
  - `total_tokens`: acotado por `min(high + rest, max_tokens)` y nunca `> raw_tokens`.
- **`SafetyCeiling`** (techo indicativo para web, documentos, `recall` y volcados sin filtro):
  - `pub fn exceeds_indicative(used_tokens: usize, next_unit_tokens: usize, ceiling: usize) -> bool`:
    - Permite cerrar la unidad en curso de forma limpia (si `used_tokens == 0`, siempre entra al menos la primera unidad sin truncar a mitad de oración salvo que exceda un límite extremo; si `used_tokens >= ceiling`, frena antes de empezar otra unidad).
- **`keep_if_smaller`** (invariante universal):
  - `pub fn keep_if_smaller(candidate: String, raw_chars: usize, fallback: impl FnOnce() -> String) -> String`:
    - Si `candidate.chars().count() > raw_chars`, descarta `candidate` y devuelve `fallback()` (el original, o el original reordenado).
    - Si `candidate.chars().count() <= raw_chars`, conserva `candidate`.

### 2. Reemplazo en `crates/unicorn-core/src/config/`

Sin migración ni alias de claves obsoletas (`#[serde(deny_unknown_fields)]` intacto):

- **`Output` (`[output]`):**
  - Se eliminan: `content_tokens`, `total_tokens`, `massive_trigger`, `massive_factor`, `after_trigger`, `massive_budget()`, `after_budget()`.
  - Se definen:
    - `min_tokens: usize` — defecto `600`, rango `200..=3000`, paso `100` (`tokens`).
    - `max_tokens: usize` — defecto `5000`, rango `1500..=16000`, paso `500` (`tokens`).
    - `search_high_percent: usize` — defecto `40`, rango `10..=80`, paso `5` (`percent`).
    - `search_rest_percent: usize` — defecto `20`, rango `0..=50`, paso `5` (`percent`).
    - `list_percent: usize` — defecto `40`, rango `10..=90`, paso `5` (`percent`).
  - Se conservan: `max_candidates` (10), `related_tokens` (120), `related_max` (3), `often_used_max` (3).
  - Validación cruzada en `layer.rs` / `catalog.rs`: `min_tokens <= max_tokens` y `search_high_percent + search_rest_percent <= 100`.
- **`WebLimits` (`[web]`):**
  - Se eliminan: `content_tokens`, `answer_content_tokens`.
  - `answer_tokens`: defecto `1500`, rango `300..=6000`, paso `100` (techo indicativo para respuesta de API inteligente).
  - Se conservan: `top` (3), `suggestions` (5), `answer_top` (1), `answer_suggestions` (4), `footer_tokens` (50), `candidates`, `timeout_secs`, `page_bytes`, `api_penalty_minutes`, `api_quota_hours`.
- **`Recall` (`[recall]`):**
  - `tokens`: defecto `1500` (actualizado desde `600`), rango `300..=6000`, paso `100`.
  - `topics`: defecto `3` (sin cambios).
- **`catalog.rs`:** actualizar `Config::numbers()`, `BOUNDS`, descripciones de unidad (`"percent"`) y validación en `layer.rs`.

## Criterios de aceptación

1. `budget.rs` cubre en tests unitarios: entrada `<= min_tokens` (`None`), transición suave justo arriba de `min_tokens` (ej. 700 con `min=600` → techo 600), escalado proporcional (2000 → 800/400), tope en `max_tokens` (150.000 → 5000), `keep_if_smaller` descartando salidas más largas que el crudo y conservando las menores o iguales.
2. `Config::parse` rechaza cualquier archivo con claves eliminadas (`content_tokens`, `total_tokens`, `massive_trigger`, `massive_factor`, `after_trigger`, `web.content_tokens`, `web.answer_content_tokens`), y `unicorn settings --check FILE --compatible` devuelve `false`.
3. `Config::parse` rechaza `min_tokens > max_tokens` y `search_high_percent + search_rest_percent > 100`.
4. `cargo test -p unicorn-core config budget` pasa en verde.
