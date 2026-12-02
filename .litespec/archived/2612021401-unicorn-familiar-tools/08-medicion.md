# 08 Medición

**Estado:** done (2026-12-02): medición sin agentes hecha ([resumen](../../docs/bench-dev/v0.2.1.md)). Las corridas con agentes salen de este cambio: el usuario rehace el bench de cero con la versión final, después de [unicorn-salida-por-etapas](../2612021402-unicorn-salida-por-etapas/spec.md) (usuario, 2026-12-02: "en spec no queden pruebas pendientes de benchmark porque debo ajustar y hacerlas de 0 con la nueva versión... si no queda nada pendiente archivamos").

**Resultado:** sabemos si la superficie nueva acierta igual o mejor, con menos turnos y menos costo, también con un modelo chico.

## Contrato

- **Sin agentes** (siempre): primer acierto y tokens en los dos corpus, contra la línea base del paso 00 y contra grep, con las consultas sin sesgo. Las consultas del bench se traducen a la sintaxis nueva (`--regex X --exclude *.md` → `rg X -g '!*.md'`).
- **Con agentes** (con OK del usuario, gasta cuota): 1 corrida, native y unicorn en la misma tanda:
  - Sonnet (comparable con `bench/v0.1.3/first-hit-sonnet.csv`);
  - un modelo chico o intermedio (por ejemplo Haiku u opencode free), que es el público al que más le importa la sintaxis familiar.
  - Métricas: acierto, turnos, llamadas por pregunta, costo, y **qué flags usa la IA** (si `--words` y `--weight` se usan; si no se usan, se evalúa sacarlos).
- **Potion:** al final, sin agentes, primer acierto con y sin potion. Si no suma, se evalúa sacarlo.
- **Resumen** en `.litespec/docs/bench-dev/`, con lo que no mejoró. No va a los README.
- Los prompts del bench (`bench/prompts/variants/`) se actualizan a la superficie nueva.

## Tareas

- [x] Traducir las consultas del bench y medir sin agentes (`volume.py --familiar`; potion medido: no suma).
- [x] Prompts del bench actualizados.
- [x] Resumen y estado final del spec.

Excluido: corridas con agentes (Sonnet, MiniMax, modelo chico) y w01–w03 con costo. No se corrieron; van al bench nuevo que el usuario rehace de cero con la versión final.

## Aceptación

- Las metas de la verificación global del spec, cumplidas o explicadas.
