# 07 · Documentación viva

## Resultado

La documentación describe en presente lo que hace el sistema, sin historia (esa queda en este spec).

## Tareas

- [ ] `.litespec/docs/memoria.md`, «Corrida»:
  - tanda base y tandas extra;
  - los dos estados (se cede entre bloques, nunca durante uno);
  - `AWAY_AFTER`, `AWAY_BUDGET` y `while_away`;
  - señales por sistema y qué pasa si son desconocidas;
  - `llama-server` atado a la corrida (job object en Windows, `PR_SET_PDEATHSIG` en Linux; macOS sin cobertura);
  - prioridad efectiva (Below Normal; nice 19 en Linux por `Nice=10` + `nice -n 10`).

  Mover a «Sin verificar» las señales de Linux (`IdleHint` según escritorio) y de macOS hasta probarlas.
- [ ] `.litespec/docs/instalador.md`: límite de la tarea de Windows (`PT3H`) y su relación con la corrida; opción de Avanzado › Memoria.
- [ ] `.litespec/docs/cli.md`: `[sessions] while_away` en `unicorn.toml`; campos nuevos de `last_run`.
- [ ] `.litespec/docs/benchmarks.md`: feature `dev-pace` (para qué sirve, cómo se compila, que no entra en la compilación normal) y la prueba corta del paso 06. Mencionar `test-loopback` en el mismo lugar: «features de compilación».
- [ ] `.litespec/docs/estado.md`: `sessions-pace.jsonl` (solo con `dev-pace`).
- [ ] `AGENTS.md`: solo si cambia el mapa (no se espera). README: una línea si menciona el ritmo de la memoria de sesiones.

## Aceptación

- Cada doc nombra el código que implementa lo que describe (`pace.rs`, `run.rs` `Model`, `system.rs`, `server.rs`).
