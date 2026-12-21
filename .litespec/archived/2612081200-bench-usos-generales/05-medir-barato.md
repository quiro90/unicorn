# 05 · Medir barato y sin intervención

Pedido del usuario el 2026-12-08: pasarle un prompt al agente y que haga todo solo, sin pasos manuales ni reinstalar Unicorn, con pruebas que gasten poco.

- [x] **Un solo prompt.** `MEDIR.md` es la entrada para el agente: primero el preflight, después la corrida en segundo plano y por último el informe. El modo manual queda como alternativa.
- [x] **Nombres.** Las corridas se guardan en `unicorn-bench/runs/<fecha UTC>_<agente>_<modelo>_<id>`. Corpus y perfiles van en las carpetas hermanas `-corpus` y `-profiles`, y `clean.py` valida ese formato.
- [x] **Login único.** El login aislado de Codex se guarda en `codex-auth/<sandbox>` y ya no depende del hash de la suite. La configuración se rehace en cada corrida. Los clientes externos exigen su credencial por variable de entorno antes de gastar; en Claude Code sale de `claude setup-token`.
- [x] **Control único.** Hay un control por variante y por corrida, en `controls/`, en lugar de uno por caso. La corrida completa baja de 28 a 16 sesiones.
- [x] **Adaptadores.** Antes de medir se comprueban los flags de cada cliente con `--help`. Claude Code recibe Git Bash en Windows. La auditoría busca `CLAUDE.md`, `.claude` y `opencode.json` en las carpetas padre.
- [x] **Memoria.** M1 y M2 ya no tienen notas en el corpus: la decisión solo existe en la memoria sembrada. La cita se coteja con esa memoria.
- [x] **Godot como G1.** Absorbe el spec «Medición independiente sobre Godot». `godot.py` descarga una vez y extrae verificando el SHA y el bloque de referencia. Corre solo con `--case G1`, con el índice fuera del tiempo de respuesta y su propio límite. Se borra `bench/godot/`.
- [x] **Docs.** Se reescribieron la entrada de `bench/`, el README de la suite y la nota viva de benchmarks. Los enlaces al histórico borrado ahora apuntan a `a5e8afe`.
- [x] **Ajuste final del usuario («hazlo que corra todo… a nivel raíz de bench»).** El prompt pasa a `bench/MEDIR.md`. G1 entra en la corrida por defecto: 2 controles y 16 tareas. Claude Code, MiniMax y OpenCode usan el login de siempre de la persona, sin token, con su configuración personal apagada por flags o con un `XDG_CONFIG_HOME` vacío. Solo Codex mantiene el login aislado, que se hace una vez.

Aceptación: con Unicorn instalado, la persona le pasa `MEDIR.md` a cualquiera de los cuatro clientes y obtiene el informe de los siete pares. Antes de eso, solo hace un login o define una credencial, una vez por equipo.

## Verificación · 2026-12-08

11 tests offline rápidos OK; corrida simulada de F1, F2, W1, M1 y M2 con 2 controles nuevos y 8 reutilizados. Siguen pendientes, a cargo del usuario, la suite offline completa (F3 genera 1.000 DOCX) y la primera corrida real de cada cliente.
