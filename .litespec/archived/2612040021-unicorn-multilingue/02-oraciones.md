# 02 Oraciones en cualquier escritura

**Estado:** done (2026-12-04): descartado por evidencia, código revertido.

**Resultado:** `distill` corta oraciones en japonés, chino, árabe, hindi y en las escrituras sin mayúsculas. La reducción elige oraciones en lugar de párrafos enteros.

## Contrato

- **Hoy:** `distill/text.rs::sentences` corta en `. ? !`, espacio y mayúscula, dígito o `" ' ¿ ¡`. La usan `distill/context.rs` y `text.rs`.
- **Reglas propias, primero:**
  - `。 ！ ？ ｡` cortan sin pedir espacio ni mayúscula;
  - `؟ । ॥ ።` piden espacio;
  - si lo que sigue es de una escritura sin mayúsculas, alcanza con el espacio;
  - las comillas de cierre (`」 』 » "`) quedan con su oración.
  
  El tailandés no tiene puntuación de oración (separa con espacios): queda como párrafo, salvo que el paso 03 adopte ICU4X, en cuyo caso se evalúa `SentenceSegmenter` para él.
- `Use e.g. this one. Then 2 more.` sigue dando 2 oraciones (test en `distill/mod.rs`).

## Tareas

- [x] Reglas nuevas y tests: `認証に失敗しました。再試行してください。` da 2; `「完了」と表示された。次へ。` deja `」` en la primera; `هل يعمل؟ نعم.` da 2; `यह चलता है। अगला।` da 2.
- [x] Medir los hechos de `distill` en las páginas del corpus contra la base.

## Aceptación

- Tests en verde y más hechos o menos caracteres en `distill` para japonés, chino, árabe e hindi, sin retroceso en `bench/blink` (web).

## Estado de la medición

- Reglas implementadas en `distill/text.rs::sentences` (`starts_sentence`, `is_closing_quote`), con el test `sentences_in_scripts_without_spaces_or_case`.
- `bench/multilingue --label s12`: sin cambios en las páginas, porque los tokens CJK seguían siendo frases.
- Con la segmentación del paso 03 (`C` contra `C-nosent`, regla anterior): mismos hechos y páginas apenas más cortas con la regla anterior (ja 1480 → 1471, ar 1817 → 1779, hi 1671 → 1627). **No aporta: se descartó** y `distill/text.rs` volvió a la versión de antes (`git checkout`), con sus tests.

Docs: none (sin cambio de comportamiento).

