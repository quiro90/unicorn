# 05 Medición final mínima

**Estado:** done (2026-12-01).

**Resultado:** sabemos si el ranking nuevo cumple las metas sin agentes. Si el usuario lo pide, también si baja los turnos con un agente.

## Contrato

- **Sin agentes** (siempre): primer acierto, posición y caracteres en los dos corpus, contra la línea base del paso 00 y contra grep.
- **Con un agente** (opcional, con OK del usuario porque gasta cuota): Sonnet u Opus, 1 corrida, **con native en la misma tanda** para que la caché del prompt sea comparable. Métrica principal: llamadas y turnos por pregunta. El costo es secundario.
- **Resumen** en `.litespec/docs/bench-dev/`, con lo que no mejoró. No va a los README.

## Tareas

- [x] Medición sin agentes y resumen.
- [x] Corrida con agente, si el usuario la autoriza.
- [x] Estado final del spec.

## Aceptación

- Las metas del spec, cumplidas o explicadas.

## Hecho

- Sin agentes ([resumen](../../docs/bench-dev/first-hit.md), datos en [`bench/v0.1.3/`](../../../bench/v0.1.3/README.md)):
  - llama.cpp: 93 %, con mediana de 1176 caracteres (meta 1000: crece porque el primer resultado es la definición con su código);
  - repo desconocido: 56 % contra 72 % de grep.
- Checks: fmt, clippy (también `--no-default-features`), `cargo test --workspace` y `go test` del instalador, en verde.
- Corrida con Sonnet (OK del usuario), las tres variantes en la misma tanda, 1 corrida ([resumen](../../docs/bench-dev/first-hit.md#con-un-agente-sonnet-55-2026-12-01)): mismo acierto; solo-Unicorn −12 % de costo por mediana contra native (en v0.1.2 era +9 %), 1 turno menos por pregunta (4,21 → 3,07). Gana en las preguntas que hacen dar vueltas a native y pierde por poco en las simples. En web cuesta más que native.
