# Prueba básica de `unicorn-lean-output` (2026-12-01)

> **No son resultados definitivos.** Es la prueba mínima con la que cierra el spec [`unicorn-lean-output`](../../.litespec/archived/2612010124-unicorn-lean-output/spec.md): una sola corrida por caso, con Sonnet, sin la variante native. El binario todavía se reporta como `unicorn 0.1.2` y está compilado sin embeddings (solo léxico). No se citan en los README. La medición general con varios modelos va aparte.

Resumen: [`.litespec/docs/bench-dev/v0.1.3.md`](../../.litespec/docs/bench-dev/v0.1.3.md).

| Archivo | Qué es |
|---|---|
| [`volume.csv`](volume.csv) | Volumen de salida de las 62 consultas de `bench/volume-queries.json` (`bench/volume.py`), para comparar con [`../v0.1.2/volume-lexical.csv`](../v0.1.2/volume-lexical.csv) |
| [`sonnet-5-5.csv`](sonnet-5-5.csv) · [informe](sonnet-5-5.md) | Corrida válida: mixed y unicorn, 1 vez cada una |
| [`sonnet-5-5-r1.csv`](sonnet-5-5-r1.csv) · [informe](sonnet-5-5-r1.md) | Primera corrida, con dos fallos de Unicorn que se arreglaron después (memoria de búsqueda compartida entre corridas y `-w` con un patrón terminado en `\(`). Se guarda como evidencia |
| [`first-hit.csv`](first-hit.csv) → [`-01`](first-hit-01.csv), [`-02`](first-hit-02.csv), [`-03`](first-hit-03.csv), [`-final`](first-hit-final.csv) | `unicorn-first-hit` en llama.cpp: primer acierto por consulta (`rank`, `first_hit`) antes, después de cada paso y al final ([resumen](../../.litespec/docs/bench-dev/first-hit.md)) |
| [`grep.csv`](grep.csv) | Los 72 Grep nativos de v0.1.2 reproducidos con `rg` |
| [`unicorn-first-hit.csv`](unicorn-first-hit.csv) → [`-final`](unicorn-first-hit-final.csv) · [`unicorn-grep.csv`](unicorn-grep.csv) | El mismo análisis sobre Unicorn en `8871e4362d53` (repo que el modelo no conoce), con [`bench/first-hit-unicorn.json`](../first-hit-unicorn.json) |
| [`first-hit-sonnet.csv`](first-hit-sonnet.csv) · [informe](first-hit-sonnet.md) | Sonnet con el ranking de `unicorn-first-hit`: native, mixed y unicorn en la misma tanda, 1 corrida |
