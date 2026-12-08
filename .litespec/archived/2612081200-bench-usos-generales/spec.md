# Benchmark corto con y sin Unicorn

Estado del cambio: **done** (2026-12-08). Archivo pedido por el usuario el 2026-12-08 («esos spec de bench lo adaptas y lo archivas»). Absorbe el spec «Medición independiente sobre Godot», que ahora es el caso opcional G1.

**Resultado.** La persona le pasa [MEDIR.md](../../../bench/general/MEDIR.md) al agente que quiere medir: Codex CLI, Claude Code, MiniMax Code u OpenCode. El agente corre todo solo, sin desinstalar Unicorn:
- el mismo cliente y modelo resuelven siete consignas chicas, cada una en dos perfiles aislados, sin Unicorn y con Unicorn;
- un control por variante, al inicio, prueba que cada perfil es legítimo;
- el informe queda en `unicorn-bench/runs/<fecha UTC>_<agente>_<modelo>_<id>/report.md`.

**Continuidad.** El kit anterior se borró del árbol y se consulta en Git (`bench/archive/`, commit `a5e8afe`). Ninguna pregunta, respuesta ni medición del kit anterior alimenta la suite nueva. `bench/godot/` se integró a `bench/general/`.

| Paso | Depende de | Estado |
|---|---|---|
| [01 · Archivar el kit anterior](01-archivo.md) | — | done; reemplazado en 05 |
| [02 · Preparar los casos](02-escenarios.md) | — | done |
| [03 · Ejecutar ambas variantes](03-corridas.md) | 02 | done |
| [04 · Calificar y entregar el recorrido](04-informe.md) | 01, 02, 03 | done |
| [05 · Medir barato y sin intervención](05-medir-barato.md) | 03, 04 | done |

**Verificación final (2026-12-08).**
- Pasaron 11 tests offline (53 s). Cubren limpieza, nombres concurrentes, métricas, consignas congeladas, calificación de memoria, la falta de la descarga de Godot, preflight con hook heredado, fallos y reintentos, límites, backends e importación manual.
- Una corrida simulada de F1, F2, W1, M1 y M2 creó `runs/<fecha>_simulated_offline_<id>` con sus carpetas hermanas. Hubo 2 controles nuevos y 8 reutilizados. M1 y M2 salieron incorrectos sin Unicorn y correctos con Unicorn.

**Pendiente, a cargo del usuario:**
- la suite offline completa (incluye F3 con 1.000 DOCX y supera un minuto);
- la primera corrida real de cada cliente;
- la descarga de Godot para G1.

Los adaptadores de Claude Code, MiniMax y OpenCode todavía no se validaron con un modelo real.
