# 08 Medición

**Estado:** pending.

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

- [ ] Traducir las consultas del bench y medir sin agentes.
- [ ] Prompts del bench actualizados.
- [ ] Corridas con agentes, si el usuario las autoriza.
- [ ] Resumen y estado final del spec.

## Aceptación

- Las metas de la verificación global del spec, cumplidas o explicadas.
