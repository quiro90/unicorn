# Medir un agente con y sin Unicorn

Este archivo es el prompt para el agente que coordina la medición. La persona te dio el cliente y el modelo. Si falta el identificador exacto del modelo, pedilo. Trabajá desde la raíz del repo y hacé todo vos. Las respuestas que se miden salen de sesiones nuevas que abre el runner, cada caso en dos variantes: una sin Unicorn y otra con Unicorn. Unicorn sigue instalado y el cliente usa el login de siempre de la persona.

| Cliente | `--agent` |
|---|---|
| Codex CLI | `codex` |
| Claude Code | `claude-code` |
| MiniMax Code | `minimax-code` |
| OpenCode | `opencode` |

## Dónde va cada cosa (obligatorio)

| Qué | Dónde | Quién lo escribe |
|---|---|---|
| Corridas, corpus, perfiles, logins aislados | `C:\unicorn-bench\` (`runs\`, `corpus\`, `profiles\`, `codex-auth\`) | el runner |
| Código de Godot (ZIP, una vez por equipo) | `C:\unicorn-bench\cache\` | `godot.py --download` |
| Tus notas, logs y archivos temporales | `C:\unicorn-bench\runs\<tu corrida>\notes.md` (o junto a él) | vos |
| Resultado final: tablas y observaciones | `bench\resultados\<corrida>.md` del repo | el runner (tablas) y vos (observaciones) |

- No pases `--work-root`: el runner y `godot.py` ya usan `C:\unicorn-bench`. En Linux y macOS es `~/unicorn-bench`.
- **Godot:** solo con el comando del paso 1. No clones ni descargues Godot de otra forma ni en otra carpeta. Si el ZIP ya está, el comando termina enseguida y no baja nada.
- **No escribas en ningún otro lugar:** ni en la raíz de `C:\`, ni en el home, ni en carpetas del sistema, ni en el repo fuera de tu archivo de `bench\resultados`.
- **No modifiques nada:** ni el código del repo (`bench\general\`, `crates\`, etc.), ni la configuración del cliente, ni Unicorn. Si algo falla, informá el error tal cual y parate; no lo parchees.
- No toques corridas de otros agentes en `C:\unicorn-bench\runs\`.

## Pasos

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

   Si quedan intentos inválidos por infraestructura, podés repetirlos una vez con `--resume RUN --retry-invalid`.
4. **Resultado.** Al terminar, el proceso imprime `RUN=` (la evidencia) y `RESULTADOS=` (el archivo en `bench\resultados\`, con nombre `<fecha UTC>_<agente>_<modelo>_<id>.md`). Las tablas ya están: no las edites ni crees otro archivo. Completá solo la sección `## Observaciones`:
   - Solo problemas reales que afecten la medición o la conclusión: un intento inválido y su causa, un error del cliente o de Unicorn, un caso cuya nota no refleja lo que pasó. Con la evidencia (ruta del intento y el dato concreto).
   - Si no hubo problemas, dejala vacía. No repitas las tablas ni agregues opiniones generales.

   A la persona entregale la ruta de `RESULTADOS=`.

Si la persona pide algo más corto, usá `--case` con los casos que quiera; por ejemplo, `--case F1`.
