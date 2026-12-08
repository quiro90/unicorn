# Siete usos generales con y sin Unicorn

Desde la raíz del repo, Python 3.11+ y biblioteca estándar. Son las siete consignas de [cases.json](cases.json), congeladas antes de medir: F1 configuración activa, F2 flujo de error, F3 política DOCX entre 1.000 documentos, W1 búsqueda web, W2 lectura de URL, M1 decisión previa y M2 proyecto correcto. Se usa el mismo agente, modelo, esfuerzo, consigna, corpus, red y límite de llamadas/tiempo en cada par. El orden se alterna por caso. El histórico no es una dependencia.

## Preparación y preflight

No hay descargas automáticas. Hace falta Unicorn instalado con sus modelos Blink y el agente instalado. El adaptador automático implementado es Codex CLI; se consultaron `codex-cli 0.173.0`, `exec --help` y el diagnóstico local de contexto. Otros clientes tienen recorrido manual y no se declaran verificados.

`--preflight` prepara datos y perfiles, inspecciona el contexto local con `codex debug prompt-input` y no envía una tarea a un modelo. Puede demorar más de un minuto para los siete casos; un caso es suficiente para resolver primero los requisitos del equipo. Verifica primero un caso:

```powershell
python bench/general/run.py --agent codex --model gpt-6.2-sol --case F1 --preflight
```

El comando imprime `RUN=...`. Usá esa ruta como `R` en los comandos siguientes. El modelo es una selección explícita; reemplazá `gpt-6.2-sol` por el elegido. No se comprueba su disponibilidad con una llamada paga durante el preflight.

En Windows, `unelevated` no soporta las denegaciones de lectura y el runner bloquea la corrida. Se genera `windows.sandbox = "mxc"`. Si el equipo no soporta MXC, prepará el sandbox elevado de Codex antes de medir y elegí `--windows-sandbox elevated` al crear la corrida. El runner no provisiona cuentas, no cambia ACL personales y no debilita el aislamiento como fallback. Véanse [permisos](https://developers.openai.com/codex/permissions), [sandbox de Windows](https://developers.openai.com/codex/windows) y [descubrimiento de skills](https://developers.openai.com/codex/skills).

Los perfiles usan el keyring soportado por Codex. No se copia `auth.json` ni ninguna clave del entorno. Autenticá una vez cada uno de los dos `CODEX_HOME` aislados indicados en `R/manual/F1/native.json` y `unicorn.json`. En PowerShell, después de cerrar cualquier cliente abierto en ese entorno:

```powershell
$env:CODEX_HOME = (Get-Content 'R/manual/F1/native.json' -Raw | ConvertFrom-Json).CODEX_HOME
codex login
$env:CODEX_HOME = (Get-Content 'R/manual/F1/unicorn.json' -Raw | ConvertFrom-Json).CODEX_HOME
codex login
Remove-Item Env:CODEX_HOME
```

Si tu terminal tenía `CODEX_HOME` establecido, guardá su valor antes y restauralo al terminar; el runner no cambia el entorno del proceso padre. El login puede abrir el navegador y superar un minuto. La autenticación queda en el almacén seguro, nunca en los materiales del caso o informes. Los dos perfiles se reutilizan al reanudar esa corrida; sus sesiones son efímeras.

## Lectura de control, un par y siete pares

Los siguientes comandos **invocan al agente, pueden consumir crédito y superar un minuto**. `--allow-credit` declara que la persona que los lanza autoriza ese gasto. El runner nunca invoca un modelo desde preflight.

```powershell
# Verificar ambos perfiles sin medir la consigna (dos sesiones extra de control).
python bench/general/run.py --agent codex --model gpt-6.2-sol --resume R --verify-profiles --allow-credit
# Medir el par F1 ya preparado; vuelve a verificar el control en sesiones nuevas.
python bench/general/run.py --agent codex --model gpt-6.2-sol --resume R --allow-credit
# Las siete pruebas: nueva corrida, tras resolver los requisitos anteriores.
python bench/general/run.py --agent codex --model gpt-6.2-sol --allow-credit
```

Los dos perfiles de autenticación se reutilizan entre corridas bajo la misma raíz y versión de la política. Una vez autenticados al probar F1, el comando de las siete funciona directamente. Para preparar las siete y autenticar antes de lanzar por primera vez, usá `--preflight` sin `--case`, hacé los dos logins y luego `--resume R --allow-credit`. El runner falla y conserva el intento si falta autenticación; no usa la instalación personal como fallback.

Para elegir otro caso desde cero, `--case F2` (o F3, W1, W2, M1, M2). `--effort medium`, `--timeout 180` segundos por sesión y `--max-calls 30` son los valores iniciales; se guardan para la reanudación. Seleccionar `--agent manual` exporta paquetes; `--agent simulated --model offline` ejecuta el doble sin red ni crédito.

Cada consigna usa una sesión nueva, además de una sesión independiente de lectura de control por variante. La comparación contiene catorce respuestas de tarea; las lecturas de control no cuentan como resultados ni tiempo de respuesta. El control exige leer `control.txt`, que la lectura nativa no contenga intervención de hook/skill/Unicorn, que el perfil habilitado lea con `unicorn cat`, y que un archivo testigo fuera del corpus resulte inaccesible. Configuración, skills inesperadas, corpus modificado, timeout y fallos de infraestructura invalidan el intento. No basta ocultar el ejecutable del PATH.

Se conservan por separado los perfiles nativos y habilitados: sin instrucciones del repo ni personales, sin hooks heredados y con `HOME`, `USERPROFILE`, `CODEX_HOME`, configuración, PATH, índice y memoria de prueba. El perfil habilitado usa la skill versionada, una copia aislada del ejecutable y modelos instalados compartidos para lectura. `apis.toml` conserva solo ids/modelos/URLs sin credenciales; las claves se resuelven mediante el almacén seguro existente. Se rechazan URLs de API con credenciales o query. Los fallbacks/proveedores se registran solo cuando la traza los expone, sin inferirlos del resultado. No hay diagnóstico WSM adicional automático.

## Datos, calificación e informe

Por defecto se generan tres raíces hermanas fuera del checkout: corpus, perfiles y evaluador. En Windows se usa `%PUBLIC%/unicorn-bench`; en otros sistemas, el temporal del sistema. `--work-root RUTA` permite elegir una raíz externa sin instrucciones en sus padres. El agente solo puede leer su corpus; repo, evaluador, informes y otros casos quedan denegados. Las soluciones y rúbrica permanecen en el checkout, inaccesibles desde el sandbox.

La semilla predeterminada es `261208`. El DOCX tiene metadatos ZIP fijos. F3 contiene exactamente 1.000 documentos bajo `policies/`, más un lector DOCX de biblioteca estándar disponible idéntico en ambos perfiles. Las notas legibles son iguales; el almacén de recall se siembra con el esquema vigente y la identidad del directorio real. Se excluyen el historial personal y Gemma. Índices, cachés y memorias de ejecución se reinician antes de cada control y tarea; no se reutiliza la conversación del control.

El informe es **`R/report.md`**, junto a `run.json`, `preflight/`, paquetes `manual/` e `attempts/CASO/VARIANTE/NNN/{control,events,result}.json`. Incluye versión de agente/Unicorn, modelo/esfuerzo, semilla, hashes, perfil validado, orden, respuesta, citas, tiempo de preparación, control y respuesta, llamadas, caracteres de salida de herramientas y uso cuando el cliente lo expone. No convierte tokens a caracteres ni compara datos ausentes. No guarda el entorno personal ni razonamiento del modelo. Redacta credenciales reconocibles; la captura se limita a estas sesiones sintéticas.

Las etiquetas son `correct`, `partial` (enumera qué falta), `incorrect` e `invalid`. Se exige pasaje verificable en los casos locales. Las variantes usan el mismo calificador y soluciones congeladas. Los patrones automáticos son conservadores: una formulación equivalente o una cita web exige revisión manual, no se la da por correcta por coincidencia superficial. W1 y W2 permanecen `partial` con `manual_review=true` hasta revisar fuente primaria, sección y sustento de los dos hechos. Una sola pasada no permite generalizar mejoras. En el brazo habilitado se informa cuando no se observó uso de Unicorn.

`--resume R` salta intentos terminados y conserva todo lo anterior. `--retry-invalid` crea otro intento únicamente para pares inválidos; el informe muestra el último intento. Un intento interrumpido sin `result.json` se conserva y se vuelve a ejecutar en otro directorio. No se buscan CSV ajenos ni resultados por glob fuera de la corrida. Si cambió la suite o el modelo, hace falta una nueva corrida.

## Otros agentes: recorrido manual

```powershell
python bench/general/run.py --agent manual --model MODELO --case F1 --preflight
```

1. Cada paquete `R/manual/CASO/VARIANTE.json` indica cwd, entorno creado, prompt exacto, control y esquema de respuesta. No contiene soluciones. Abrí una sesión nueva del mismo cliente/modelo/esfuerzo por control y otra por tarea, desde ese cwd, con los mismos límites.
2. Aplicá un sandbox que permita solo el corpus, herramientas del sistema y red pública; denegá evaluador, repo, otros casos y ejecutables/integraciones de Unicorn en la rama nativa. Inspeccioná configuración, instrucciones de padres, skills, hooks, wrappers y plugins efectivos. Si el cliente no puede probar estos límites, el intento no es válido. Los perfiles Codex exportados son una referencia; no configuran automáticamente otros clientes.
3. Ejecutá el control del paquete, conservá la traza y verificá el bloqueo del testigo externo. Reiniciá índices/memorias controlados y abrí otra sesión para pegar `prompt` sin cambiar un byte. Registrá la versión real del cliente, modelo y límites; guardá citas y respuesta en JSON.
4. Convertí la captura al protocolo JSONL normalizado de Codex que consume `summarize` en [run.py](run.py): `item.completed` con `command_execution` (`command`, `aggregated_output`, `exit_code`), `web_search` o `mcp_tool_call`, y `agent_message.text` con JSON `answer/evidence`. Conservá la traza original como evidencia local de revisión. No inventes texto de herramientas ni datos de uso que el cliente no exponga.
5. En una carpeta externa `CAPTURA/CASO/VARIANTE.json` guardá `control_events`, `events`, `response_s`, `filesystem_verified` (solo tras verificarlo), `client_version`, `model`, `effort`, `timeout`, `max_calls` y `error` (null si no hubo fallo). Los límites y el modelo deben coincidir con `run.json`. Importá con el mismo calificador:

```powershell
python bench/general/run.py --agent manual --model MODELO --resume R --import-manual CAPTURA
```

No hay promesa de soporte verificado para ese cliente hasta pasar su lectura de control. El informe manual identifica los datos que todavía requieren revisión.

Para registrar una revisión de citas o de una formulación equivalente sin modificar el veredicto automático ni su evidencia:

```powershell
python bench/general/review.py --run R --case W1 --variant native --status correct --reason "Ambos hechos respaldados por RFC 6585 §4" --source "URL y pasaje cotejados"
```

No se puede convertir un intento inválido en correcto mediante revisión: requiere repetir el intento con el aislamiento reparado.

## Verificaciones y aceptación real

```powershell
python -m unittest discover -s bench/general -v
python bench/general/check_recall.py --work-root RUTA_EXTERNA
```

La suite offline simula siete pares, consignas/hashes iguales, distractor, parcial, contaminación por hook, error web, reanudación e independencia del histórico/perfil personal. Puede superar un minuto, especialmente creando los 1.000 documentos en Windows; pedir autorización antes de lanzarla. El smoke de recall usa el binario real y modelos instalados, sin LLM ni red.

Aceptación real a cargo de quien lanza la medición: preflight F1, autenticar los dos perfiles, verificar controles, medir F1 y revisar `control.json`, trazas y resultado; después preparar las siete y correrlas con el mismo modelo. Revisar W1/W2 contra sus RFC y dejar decisión y motivo por intento. La simulación no certifica el sandbox, disponibilidad del modelo, autenticación, web ni aislamiento observado desde una sesión real.
