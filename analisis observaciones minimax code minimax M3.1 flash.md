# Análisis de observaciones — MiniMax Code (MiniMax M3.1 Flash)

Documento de observaciones, propuestas de mejora y conclusiones sobre la medición del bench
general con y sin Unicorn.

- **Corrida:** `2026-12-09_13-54-53Z_opencode_nvidia-mistralai-mistral-large-4-1t-a52b_cy25axz4`
  (`C:\Users\Public\unicorn-bench\runs\…`)
- **Cliente:** OpenCode v2.4.3. **Modelo:** `nvidia/mistralai/mistral-large-4-1t-a52b` (52B).
- **Límites:** `--timeout 900` por sesión, `--max-calls 30`.
- **Estado:** **parcial**. 15 de 16 intentos escritos; `G1/native` quedó sin cerrar porque el
  proceso terminó por el tope de la tarea en segundo plano (4 h) y `report.md` se generó después
  con `run.report()` sobre los mismos intentos.
- **Lo que este documento NO es:** una conclusión sobre Unicorn. Con 3 intentos comparables
  válidos (F1, F2, W2) y 10 inválidos, la evidencia no alcanza para afirmar mejora general.

---

## 1. Observaciones

### 1.1 La cadena de infraestructura era el cuello de botella real

Cinco fallos encadenados hicieron que las cinco corridas anteriores terminaran sin un solo intento
válido. Todos eran del entorno de medición, ninguno del producto:

| # | Síntoma | Causa | Arreglo |
|---|---|---|---|
| 1 | `ACP terminó durante initialize` (16 intentos) | El runtime del cliente entra al directorio del caso al arrancar y el sandbox lo rechaza con EPERM en solo lectura | Conceder el caso en escritura + comparar el material antes y después de cada tarea |
| 2 | `ACP session/new: Internal service failure` | `ConfigDiscovery.discover` de OpenCode sube hasta la raíz del disco buscando `opencode.json`; el primer ancestro denegado aborta la sesión | `OPENCODE_DISABLE_PROJECT_CONFIG=1` |
| 3 | `effort not found: medium` | El nivel de esfuerzo de OpenCode son los *variantes* del modelo; el modelo de 52B solo admite `default` | Aplicar el nivel solo si el modelo lo ofrece y anotarlo en `client.settings` |
| 4 | `No hay lectura de control observable` | El cliente resuelve el alias del PowerShell de la Store a su ruta MSIX y el sandbox no la deja ejecutar (EPERM) | Fijar el intérprete al PowerShell del sistema |
| 5 | El mismo control, de nuevo | **Los permisos del sandbox estaban escritos en formato POSIX** (`C:/Users/…`). El sandbox de Codex solo resuelve rutas con separador nativo: el subtree concedido se quedaba sin permisos de directorio, así que el cliente no podía listar el caso ni entrar en él, y `PowerShell` caía a `C:\` | Rutas con separador del sistema + la raíz de trabajo concedida en lectura (el sandbox solo resuelve el `cwd` si toda la cadena de ancestros está concedida) |

El punto 5 es el que cuesta más encontrar y el que explica por qué el caso se "-"sentía" como un
problema de Unicorn: sin listado, sin `cwd` y sin terminal, el agente no puede hacer nada, y el
intento queda inválido con un motivo (`No hay lectura de control observable`) que parece del
cliente y no del entorno.

### 1.2 Lo que el modelo hizo con y sin Unicorn

| Caso | Nativo | Con Unicorn |
|---|---|---|
| F1 | 2 `Get-ChildItem -Recurse` (volcaron el árbol) + 8 herramientas del cliente | 10 comandos `unicorn ls/tree/rg/cat/recall`, chicos y dirigidos |
| F2 | `grep`/`read`/`glob` del cliente + 4 listados | `ls -la` (falló: sintaxis Unix en PowerShell), listados, `unicorn recall` (sin memoria), y 2 intentos de **ejecutar** el módulo |
| W2 | volcó 55 081 caracteres de una página web y agotó el tiempo | 2 llamadas, 4024 caracteres, 335 s |

Observaciones de comportamiento:

- **La guía cambia el verbo, no el resultado.** Con Unicorn el agente *busca con intención*
  (`unicorn rg`, `unicorn tree`) y lee poco texto; sin Unicorn *lista* y lee mucho. Eso es
  exactamente el ahorro de contexto que se buscaba, pero no se traduce solo en respuesta correcta.
- **`unicorn recall` en un caso sin memoria es overhead puro.** En F2 devolvió "no session memory
  for this" (52 caracteres) y en M1/M2 el agente se obsesionó con la memoria, no encontró nada y
  agotó el tiempo o las llamadas. La guía debería pedir que no se busque memoria cuando el caso
  no la tiene.
- **Con Unicorn el agent quiso verificar ejecutando** (`python -c`, `py -c`). No pudo: el sandbox
  no deja ejecutar `python.exe` ("El sistema no tiene acceso al archivo"). La respuesta con Unicorn
  perdió el detalle de "un solo reintento" en F2 justamente por eso. La variante nativa podía haber
  comido la misma pared.
- **El cliente tiene herramientas propias que funcionan bien** (`grep`, `read`, `glob`): son rápidas
  y devuelven poco texto. La comparación "Unicorn contra terminal" no es "Unicorn contra nada":
  contra las herramientas del cliente, la ventaja de contexto es menor.

### 1.3 Los números que sí son comparables

Solo tres intentos cerraron antes del timeout y con uso reportado:

| Caso | Variante | Llamadas | Caracteres | Tokens entrada | Tokens salida | Tokens total | Cache | Tiempo |
|---|---|---|---|---|---|---|---|---|
| F1 | nativo | 10 | 4717 | 9862 | 847 | 43 502 | 31 488 | 645 s |
| F1 | **unicorn** | 10 | **1173** | **8516** | **314** | **25 114** | **15 040** | **550 s** |
| F2 | nativo | 8 | **2683** | 8847 | 894 | **40 817** | 29 440 | **550 s** |
| F2 | unicorn | 9 | 3432 | 9149 | 609 | 51 411 | 40 192 | 692 s |
| W2 | unicorn | 2 | 4024 | 6888 | 360 | 25 139 | 17 344 | 335 s |

- **F1: ahorro claro.** Total −42 %, tokens de salida −63 %, caracteres de herramienta −75 %,
  tiempo −15 %, mismo número de llamadas. Las dos variantes acertaron lo mismo.
- **F2: el ahorro se invierte.** Total +26 %, caracteres +28 %, tiempo +26 %, una llamada más. El
  gasto extra vino de dos ejecuciones fallidas y de un `recall` sin memoria, no de las
  herramientas de Unicorn.
- **W2 no es comparable**: la nativa no terminó (9 llamadas, 55 081 caracteres, timeout).

**Conclusión del dato**: el ahorro existe cuando el agente **usa Unicorn para buscar y leer
puntual**, y desaparece cuando el agente lo usa para *explorar de más* (recalls estériles,
verificaciones por ejecución) o cuando la herramienta nativa del cliente ya hacía lo mismo.

### 1.4 Qué limita la calidad de la medición

1. **Diez de quince intentos no llegaron a responder**: 8 por timeout y 1 por límite de llamadas
   (31 > 30), 1 por contaminación. Con la primera respuesta del modelo de 52B en ~2,5 min y el
   daemon `opencode-pty` muerto dentro del sandbox (cada llamada a la terminal cuesta ~20 s en el
   respaldo), 900 s no alcanza.
2. **El modelo no devuelve el JSON pelado**: lo envuelve en un bloque markdown, el runner no lo
   parsea, `evidence` queda vacía y la rúbrica no verifica ningún pasaje. Cuatro de los cinco
   intentos válidos quedaron `partial` por eso, no por la calidad de la respuesta. El control de
   negación también saltó en F1 y F2 por frases del estilo "no hay DOCX ni memoria disponible".
3. **La regla de contaminación dio un falso positivo** en W1 nativo: el agente buscó sus
   hermanos en el directorio del caso y listó `dir /a /s unicorn` (el nombre de la variante
   hermana). La regla marca cualquier comando que mencione la palabra "unicorn". El intento
   estaba inválido igual por timeout, así que el veredicto no cambió, pero el defecto es real y
   lo dispara el layout del corpus.
4. **El sandbox no deja ejecutar `python.exe`**: no es un defecto del bench (el perfil concede
   lectura de las carpetas de las herramientas), pero condiciona lo que el agente puede hacer.
5. **La suite cambió a mitad de corrida** (`bench/general/*.py`, 14:54, otra sesión del repo): el
   `runner_hash` guardado ya no coincide y `--resume` rechaza continuar esta corrida.

---

## 2. Propuestas de mejora

### 2.1 Para que la próxima medición sea interpretable (bench)

| # | Propuesta | Por qué | Coste |
|---|---|---|---|
| P1 | **Subir `--timeout` a 2400 s y `--max-calls` a 60** | Es un parámetro, no parte de la suite: no invalida nada y ataca el factor dominante (8 timeouts) | Credit: 2–3× el de esta corrida |
| P2 | **Parsear el JSON aunque venga en bloque markdown** (en `summarize`, no en la rúbrica) | Devuelve la señal de calidad sin tocar la rúbrica congelada | Bajo; un test |
| P3 | **Corregir la regla de contaminación**: marcar solo cuando el comando *ejecuta* el binario o cuando se invoca la herramienta de skills | Hoy un `dir` de un directorio llamado "unicorn" invalida el intento | Bajo; un test |
| P4 | **Renombrar el directorio de la variante en el corpus** (`sin-unicorn` / `con-unicorn`) | Saca la colisión entre el nombre del binario y el nombre de la carpeta hermana | Bajo; toca `scenarios` y `run` |
| P5 | **Dar un directorio de trabajo al agente que no tenga ruido alrededor** | En W1 y M el agente exploró `C:\Users\Public` entero buscando el caso; el corpus vive bajo una raíz con nombre "unicorn-bench" | Medio |
| P6 | **Registrar el uso de tokens aunque la sesión corte** | 10 de 15 intentos no reportan uso: sin ese dato no se puede comparar el ahorro en el caso más común | Bajo-medio |

### 2.2 Para el entorno de medición

| # | Propuesta | Por qué |
|---|---|---|
| P7 | **Habilitar la ejecución de `python.exe`** (o declarar en la consigna que no se puede ejecutar código) | El agente quiere verificar ejecutando; sin eso, esa vía se le cierra y el resultado depende de si razonó bien o no |
| P8 | **Revisar por qué el daemon `opencode-pty` muere dentro del sandbox** | Son ~20 s por llamada a la terminal: con 10–30 llamadas por tarea, es la mitad del reloj de la sesión |
| P9 | **No dejar sesiones huérfanas** cuando el runner muere (el `taskkill` del proceso padre no alcanza a los nietos) | La corrida dejó clientes y sandboxes vivos |

### 2.3 Para la guía de Unicorn (producto)

| # | Propuesta | Por qué |
|---|---|---|
| P10 | **Que la guía ordene no buscar memoria cuando el caso no la tiene** | `unicorn recall` sin memoria es overhead puro y en M1/M2 el agente se quedó enganchado |
| P11 | **Que la guía prefiera `unicorn rg`/`tree`/`ls` a volcar listados grandes**, y que avise del costo de contexto de un `Get-ChildItem -Recurse` | F1 es el caso donde Unicorn gana 4× en caracteres: porque el agente leyó poco y bien |
| P12 | **Documentar que `unicorn cat` sale con 0 aunque la lectura falle** | El bench tuvo que reconocer el error de acceso en la salida para probar el aislamiento; un código de salida correcto lo simplifica y mejora la experiencia |

---

## 3. Conclusiones

1. **El problema real de esta medición no era Unicorn: era el entorno.** Cinco fallos encadenados
   de infraestructura dejaron cinco corridas enteras sin un intento válido, y uno de ellos
   (rutas POSIX en los permisos del sandbox) se camuflaba como un problema del cliente. Eso ya
   está resuelto y verificado con un modelo gratuito: los controles nativos y con Unicorn cierran
   (marcador leído, testigo denegado).
2. **Con los datos que hay, no se puede afirmar que Unicorn ahorre de forma general.** En F1 ahorra
   42 % de tokens totales y 75 % de caracteres; en F2 gasta 26 % más. La diferencia no es la
   herramienta: es si el agente la usa para *leer puntual* o para *explorar de más*. Un caso no
   generaliza (y el propio bench lo dice: una pasada por caso no permite inferir mejoras generales).
3. **La calidad todavía no se puede comparar.** Cuatro de los cinco intentos válidos quedaron
   `partial` porque el modelo no devolvió JSON parseable, no porque la respuesta fuera peor. Sin
   evidencia verificable, la rúbrica no distingue una respuesta buena de una mala.
4. **El factor dominante es el tiempo de sesión, no el modelo ni la herramienta.** Ocho timeouts
   con un modelo de 52B, un daemon de terminal que muere dentro del sandbox y una web que vuelca
   55 000 caracteres. Arreglar el reloj (P1, P8) es la palanca más barata antes de sacar
   conclusiones sobre el ahorro.
5. **Sobre las búsquedas web (W1/W2) no hay nada concluyente todavía.** W2 con Unicorn fue el
   único intento válido de la tanda web (2 llamadas, 4024 caracteres, 335 s) y quedó `partial`
   esperando revisión humana de la cita; W1 no tiene ningún intento válido. La comparación
   "búsqueda con Unicorn contra búsqueda nativa" sigue sin datos: es justo lo que el usuario
   pregunta, y es lo primero que hay que medir de nuevo.
6. **Lo que sí se puede afirmar hoy**: la aislamiento del sandbox funciona (testigo, checkout y
   material ajeno siguen ilegibles desde dentro), el cliente ya puede trabajar en el corpus con su
   terminal, y el runner puede producir evidencia completa por intento (llamadas, caracteres,
   tokens, tiempos, hashes) cuando la sesión llega a responder.
7. **Pendiente de decisión humana**: repetir la medición con `--timeout 2400` es una decisión de
   crédito, no técnica. Con la suite actual y ese límite, la corrida completa llevaría entre 4 y 6
   horas y dejaría los 16 intentos con veredicto.
