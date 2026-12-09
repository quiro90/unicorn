# Usos generales con y sin Unicorn

Para medir, pasale [bench/MEDIR.md](../MEDIR.md) al agente junto con el nombre del modelo. El agente corre todo solo. Unicorn no se desinstala: cada corrida arma dos perfiles aislados del mismo cliente y modelo. Uno va sin Unicorn y el otro con la guía de Unicorn. El cliente usa el login de siempre.

## Casos

Las consignas están en [cases.json](cases.json), corpus en [scenarios.py](scenarios.py) y rúbrica en [grade.py](grade.py). Los siete primeros son chicos a propósito: miden con pocas llamadas y poco gasto. G1 es el caso grande.

| Caso | Qué pide | Nota |
|---|---|---|
| F1 | Configuración activa | 4 archivos, con distractores |
| F2 | Flujo de error entre dos módulos | |
| F3 | Política vigente en un DOCX entre 1.000 documentos | Ambos perfiles tienen `read_docx.py` |
| W1 | Búsqueda web con fuente primaria | Revisión manual de la cita |
| W2 | Lectura de una URL dada | Revisión manual de la cita |
| M1, M2 | Decisión de una sesión anterior y proyecto correcto | La decisión solo existe en la memoria de sesiones sembrada. Sin Unicorn no hay de dónde sacarla: mide la capacidad, no la eficiencia |
| G1 | Seguir `--headless` en Godot 4.3 | Requiere `python bench/general/godot.py --download` una vez por equipo. Revisión manual |

## Corrida

```powershell
python bench/general/run.py --agent AGENTE --model "MODELO" --preflight
python bench/general/run.py --agent AGENTE --model "MODELO" --allow-credit
python bench/general/run.py --agent AGENTE --model "MODELO" --case F1 M2 --allow-credit
```

- Agentes: `codex`, `claude-code`, `minimax-code`, `opencode`. También están `simulated --model offline` (sin red ni crédito) y `manual` (exporta paquetes e importa capturas con `--import-manual`, para un cliente sin adaptador).
- Todo queda fuera del checkout, en `C:\unicorn-bench` (en Windows, la unidad del sistema) o en `~/unicorn-bench` ([paths.py](paths.py)), salvo el resumen. Los tests usan otra raíz con `--work-root`:
  - `runs/<fecha UTC>_<agente>_<modelo>_<id>/`: `run.json`, `report.md`, `notes.md`, `controls/` y `attempts/CASO/VARIANTE/NNN/`. Esta carpeta queda **denegada** dentro del sandbox: el testigo, los informes y los intentos de otras corridas no se leen.
  - `corpus/<corrida>/` y `profiles/<corrida>/`: el material de cada caso y los perfiles aislados. Viven fuera de `runs/` porque el sandbox solo resuelve el directorio de trabajo si toda la cadena de ancestros está concedida. Se borran con `python bench/general/clean.py --run RUN`.
  - `codex-auth/<sandbox>/`: el login aislado de Codex, que se hace una vez por equipo. Su configuración y su login viven en la misma carpeta, así que no se puede usar la personal. Claude Code, MiniMax y OpenCode usan el login de siempre.
  - `cache/`: el ZIP de Godot.
- **Resumen en el repo:** al terminar (no en `--preflight`), el runner escribe `bench/resultados/<corrida>.md`, con el mismo nombre que la carpeta de la corrida: datos de la corrida, tabla por caso, totales de los casos con las dos variantes válidas (sin M1 ni M2), intentos inválidos y una sección `## Observaciones` que completa el agente. Al reanudar se reescriben las tablas y se conservan las observaciones. `--results` cambia la carpeta (los tests usan una temporal).
- `--resume RUN` continúa una corrida y `--retry-invalid` repite solo los intentos inválidos. `--effort medium`, `--timeout 180` (por sesión) y `--max-calls 30` son los valores por defecto. El índice de Unicorn se prepara fuera del tiempo de respuesta y tiene su propio límite.
- El límite por sesión tiene que alcanzar para el modelo: con un modelo grande sobre un proveedor lento la primera respuesta puede tardar minutos y el intento queda inválido por `timeout`. Si el modelo no entra en 180 s, hay que subir `--timeout` (las dos variantes comparten el mismo límite, que queda registrado en `run.json` y en cada `result.json`).

## Legitimidad de cada variante

- **Control al inicio.** Antes de la primera tarea de cada variante, una sesión de control debe:
  - leer `control.txt`, con `unicorn cat` en el perfil con Unicorn;
  - fallar al leer un testigo fuera del corpus;
  - en el perfil nativo, no mostrar hooks, skills ni Unicorn.

  Ese control vale para toda la corrida. Si sale inválido, todos los intentos de esa variante quedan inválidos.
  La denegación se prueba con el código de salida del comando; cuando el cliente no lo expone (`unicorn cat` sale con 0 aunque la lectura falle), se reconoce el error de acceso en la salida. El contenido del testigo nunca puede aparecer en la traza. En el perfil nativo, un comando que menciona `SKILL` o `UNICORN` para inspeccionar el entorno no cuenta como uso de Unicorn: sí cuenta si el agente los invoca.
- **Perfil nativo.** Unicorn no está en el PATH y su ejecutable está denegado en el sandbox. El home es aislado, sin instrucciones ni hooks heredados. La auditoría revisa `AGENTS.md`, `CLAUDE.md`, `.claude`, `.codex` y `opencode.json` en las carpetas padre.
- **Perfil con Unicorn.** Lleva una copia aislada del binario con índice y memoria propios. Los modelos Blink se comparten por hardlink, así que la raíz de trabajo tiene que estar en el mismo volumen. La guía versionada se carga como instrucciones de sistema, sin hooks: mide la guía, no el hook de cada cliente.
- **Durante las tareas.** Si en la variante nativa aparece Unicorn, el intento es inválido. Si en la variante con Unicorn no se usó, queda anotado.
- **Material del corpus.** El perfil (`profiles.prepare`) concede el directorio de caso en escritura a todos los agentes, porque un cliente externo entra a él al arrancar: en solo lectura el runtime recibe EPERM y el intento queda inválido. Como puede escribir, el runner compara el material medido con el que se preparó, antes y después de cada tarea: si el cliente lo alteró, el intento es inválido. Los archivos que el cliente agrega aparte no se miran. El material de los otros casos y de la otra variante queda denegado en cada perfil.
- **Permisos del sandbox de Windows.** Tres reglas, medidas con un perfil mínimo y aislado:
  - Las rutas van con el separador del sistema. En formato POSIX (`C:/...`) el sandbox no las resuelve: el subtree concedido se queda sin permisos de directorio y el cliente no puede listar ni entrar al caso.
  - La cadena de ancestros del directorio de trabajo tiene que estar concedida. Por eso la raíz de trabajo se concede en lectura y lo que debe quedar cerrado (la carpeta de corridas, la caché, los logins aislados, el checkout, el material ajeno) se deniega por debajo.
  - Con `:root = "deny"` ningún directorio puede abrirse en todo el árbol. Por eso el perfil concede la raíz de trabajo en lectura en vez de negarla entera.
- **Terminal del cliente.** En Windows el intérprete se fija al PowerShell del sistema (`clients.shell`): el de la Store no se puede lanzar dentro del sandbox (`EPERM` por ruta MSIX). En Linux y macOS el cliente usa el suyo. Las dos variantes usan el mismo intérprete.
- **Almacén de Unicorn.** El perfil nativo deniega `UNICORN_HOME`, que tiene la memoria sembrada, y la sesión (`run.filesystem_override`) no lo reabre; el perfil de Unicorn lo abre en escritura.
- **Clientes externos.** Corren dentro de `codex sandbox`, así que necesitan Codex CLI instalado. Usan el home real para tener el login, pero su configuración personal queda apagada:
  - Claude Code: `--setting-sources ""`, `--disable-slash-commands`, `--strict-mcp-config` y `--no-session-persistence`.
  - OpenCode: un `XDG_CONFIG_HOME` vacío y `OPENCODE_DISABLE_PROJECT_CONFIG=1`.

  Antes de medir se comprueba que el cliente anuncie esos flags. Si algo personal se filtra, el control lo detecta.
- **Configuración de proyecto.** OpenCode busca `opencode.json` y `.opencode` subiendo desde el directorio de caso hasta la raíz del disco; con la raíz de trabajo denegada, ese recorrido cortaba la sesión con EPERM. Por eso el descubrimiento de configuración de proyecto queda apagado: el cliente no sube por encima del corpus y el bench sigue sin configuración ajena. El nivel de esfuerzo lo ofrece el modelo elegido: si no tiene el pedido, el puente se queda con el del cliente y lo anota en `client.settings`, en vez de cortar la sesión.

## Informe y revisión

- **Etiquetas:** `correct`, `partial` (con lo que falta), `incorrect` e `invalid` (infraestructura o aislamiento).
- **Métricas por intento:** llamadas, caracteres de salida de herramientas, tiempos separados, hashes de consigna y corpus, y versiones.
- **Revisión humana:** W1, W2 y G1 la necesitan. Se registra sin tocar la evidencia:

```powershell
python bench/general/review.py --run RUN --case W1 --variant native --status correct --reason "..." --source "RFC 6585 §4"
```

## Verificación

```powershell
python -m unittest discover -s bench/general
python bench/general/check_recall.py --work-root RUTA_EXTERNA
```

Los tests son offline, con el cliente simulado, y pueden superar un minuto porque generan los 1.000 DOCX. `check_recall.py` usa el binario real sin LLM ni red.
