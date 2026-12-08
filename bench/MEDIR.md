# Medir un agente con y sin Unicorn

Este archivo es el prompt para el agente que coordina la medición. La persona te dio el cliente y el modelo. Si falta el identificador exacto del modelo, pedilo. Trabajá desde la raíz del repo y hacé todo vos. Las respuestas que se miden salen de sesiones nuevas que abre el runner, cada caso en dos variantes: una sin Unicorn y otra con Unicorn. Unicorn sigue instalado y el cliente usa el login de siempre de la persona.

| Cliente | `--agent` |
|---|---|
| Codex CLI | `codex` |
| Claude Code | `claude-code` |
| MiniMax Code | `minimax-code` |
| OpenCode | `opencode` |

1. **Godot, una sola vez por equipo.** Clon superficial de unos cientos de MB. Si ya está en la caché, termina enseguida:

   ```powershell
   python bench/general/godot.py --download
   ```

2. **Preflight, sin gasto.** No invoca ningún modelo:

   ```powershell
   python bench/general/run.py --agent AGENTE --model "MODELO" --preflight
   ```

   Si falla, informá el requisito que falta con el texto del error y parate ahí. **Solo Codex:** la primera vez pide login en dos perfiles aislados. Dale a la persona los dos `codex login` con el `CODEX_HOME` de `RUN/manual/F1/native.json` y `unicorn.json`. Queda guardado para las próximas corridas.
3. **Medición.** Lanzala en segundo plano porque tarda bastante: son 8 casos, con 2 controles y 16 tareas.

   ```powershell
   python bench/general/run.py --agent AGENTE --model "MODELO" --allow-credit
   ```

4. Al terminar, abrí `RUN/report.md` (la ruta `RUN=` la imprime el proceso). Anotá en `RUN/notes.md` lo que haya fallado y entregá a la persona la ruta y la tabla. Por cada intento inválido indicá el caso, la variante y el motivo que quedó guardado en `result.json`.

Si la persona pide algo más corto, usá `--case` con los casos que quiera; por ejemplo, `--case F1`.
