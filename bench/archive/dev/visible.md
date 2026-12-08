# Evidencia visible (2026-12-04)

Mide si la línea o la frase que responde **está impresa** en el cuerpo del archivo o de la sección correctos, no solo si se encontró su rango. Es del cambio [`unicorn-evidencia-visible`](../../.litespec/archived/2612040102-unicorn-evidencia-visible/spec.md).

## Cómo repetirlo

```
cargo build --offline
python bench/visible.py target/debug/unicorn.exe
```

- Crea fixtures en un directorio temporal, con `UNICORN_HOME` propio (sin modelos: **solo léxico**) y `UNICORN_STATS=0`. No usa la red ni la instalación personal.
- Local: `total_tokens` B y `content_tokens = min(800, B)` con B = 400, 800 y 1.100. Web (`unicorn admin page`): `[web] content_tokens` B con B = 30, 60, 400, 600, 800 y 1.100 (30 y 60: cabe el código solo, no el par).
- Si existe `bench/work/multilingue/docs`, suma `ja-nl2` y `zh-nl1` de `bench/multilingue/queries.json`.
- Columnas: caso, presupuesto, ubicación, evidencia en el cuerpo correcto (excluye cabeceras, pies y anexo), tokens estimados de la salida. Web suma `isolated` (el código salió sin su condición).
- Para comparar con otra revisión: compilarla en un worktree temporal con `--target-dir` del repo (reusa dependencias, ~40 s) y copiar el binario afuera antes de recompilar el árbol actual.

## Resultado

Base: 7bb4100 (binario debug). Después: árbol del cambio. Igual en los tres presupuestos locales.

| Caso | Base ubic./evid. | Después ubic./evid. | Tokens base → después |
|---|---|---|---|
| `cat long.rs --words refresh_delay` | 1/0 | 1/1 | 18 → 50 |
| `rg TTL_SECS --words "cache refresh"` (`b.rs`) | 0/0 | 1/1 | 68 → 85 |
| `rg İD_VALUE` (control turco) | 1/1 | 1/1 | 39 → 39 |
| `ja-nl2` | 1/0 | 1/1 | 346/733/1014 → 354/753/1008 |
| `zh-nl1` (control) | 1/1 | 1/1 | 342/725/1038 → 358/757/997 |

| Web par condición + código | Base | Después |
|---|---|---|
| 30 tokens | sección sí, par no, **código aislado** | sección sí, par no, sin código aislado |
| 60 a 1.100 | par completo (56 tokens) | igual |

Sin pérdidas en estos casos. El control turco conserva `İ`.

## Pruebas deterministas (embeddings inyectados)

En `distill/mod.rs`, con un motor de prueba que da similitud alta solo al texto con la respuesta; **no** validan la calidad de Blink:

- `a_semantic_window_keeps_its_paraphrase_whole`: con solo léxico el párrafo se recorta a la mención; con señal semántica la paráfrasis llega entera.
- `a_late_section_is_embedded_past_the_cap`: 320 bloques; la respuesta al final y al principio entra en el lote de 300 y se ve con su sección.
- `more_sections_than_slots_are_sampled_end_to_end`, `an_example_comes_with_its_condition_or_not_at_all` (inglés y japonés).

**Sin medir:** la comparación con Blink real (juego `bench/blink`) y el bench multilingüe completo. No se corrieron por pedido.
