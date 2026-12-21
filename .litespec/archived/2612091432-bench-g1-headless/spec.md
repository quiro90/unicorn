# G1: la validación de --headless acepta la forma con constantes de la revisión fijada

Estado del cambio: **done** (2026-12-09). Pedido por el usuario el 2026-12-09 («Arreglar G1 primero y medir los 8») tras fallar el preflight completo con `ERROR: La revisión no satisface la rúbrica de --headless. Revisar antes de medir.`. Autoriza la corrección del chequeo y, con ella, la corrida completa de 8 casos.

## Objetivo y alcance

- **Objetivo observable:** el preflight sin crédito pasa con los 8 casos (incluido G1) usando el ZIP ya descargado de Godot 4.3-stable @ `77dcf97d82cbfe4e4615475fa52ca03da645dbd8`, y después corre la medición completa con `--allow-credit`.
- **Alcance:** solo `bench/general/godot.py` (`reference`) y su cobertura en `bench/general/test_general.py`. No cambian la consigna de G1, la rúbrica de calificación (`grade.py`), el SHA fijado, el tag ni el formato del ZIP de caché.

## Hallazgos verificados (explore, 2026-12-09)

- En la revisión fijada, `main/main.cpp` línea 1311 (`} else if (arg == "--headless") {`) asigna `audio_driver = NULL_AUDIO_DRIVER;` y `display_driver = NULL_DISPLAY_DRIVER;` dentro del bloque.
- Las constantes se definen en el mismo archivo: `static const String NULL_AUDIO_DRIVER("Dummy");` y `static const String NULL_DISPLAY_DRIVER("headless");`.
- `reference()` (`bench/general/godot.py:52-60`) exige los literales `"headless"` y `"Dummy"` dentro de las 8 líneas del bloque; con la forma con constantes falla siempre, así que G1 no se puede medir. Verificado contra el ZIP de caché (`%PUBLIC%\unicorn-bench\cache\godot-77dcf97d82cbfe4e4615475fa52ca03da645dbd8.zip`, comentario del ZIP == SHA).
- El spec archivado `2612081200-bench-usos-generales/02-escenarios.md` fija la rúbrica de G1 como «controladores headless y Dummy, cita del bloque de `main/main.cpp`»: lo que importa es el vínculo semántico del bloque con esos controladores, no la forma literal.

## Decisiones

- El bloque `--headless` satisface la rúbrica si asigna el literal esperado o una constante cuyo valor literal (definida en el mismo `main/main.cpp` como `static const String NOMBRE("valor");`) es el esperado: display → `"headless"`, audio → `"Dummy"`. Se conserva el rechazo cuando la revisión no vincula el bloque con esos controladores.
- **Continuidad:** `extend` — `godot.py` gana la resolución de constantes; se conserva la forma literal directa. Compatibilidad: `not-applicable` (herramienta interna de bench sin consumidores externos; `extract()`, el ZIP de caché y `run.py` no cambian).

## Aceptación

- Test nuevo en `test_general.py`: `reference()` acepta un `main/main.cpp` sintético con la forma con constantes, acepta la forma literal directa y rechaza uno sin el vínculo headless/Dummy. **Verificado** (2026-12-09).
- `python -m unittest discover -s bench/general` pasa: 14 tests en 230 s, OK (2026-12-09).
- Preflight completo (8 casos, incluido G1) pasa sin crédito con el cliente real: `RUN=C:\Users\Public\unicorn-bench\runs\2026-12-09_03-53-55Z_opencode_nvidia-mistralai-mistral-large-4-1t-a52b_8g0vwl09` (2026-12-09).

## Pasos

Cambio chico de un solo paso, inline (ver contrato de especificación):

1. Corregir `reference()` en `bench/general/godot.py` para resolver constantes `NULL_*_DRIVER` del mismo archivo y agregar los tests en `bench/general/test_general.py`. Estado: **done** (2026-12-09). La corrida con `--allow-credit` que siguió es trabajo del usuario, fuera de este cambio.

## Cierre (2026-12-09)

- Paso único hecho y verificado (test de `reference()` y preflight de 8 casos sin crédito).
- Docs: sin cambios en `.litespec/docs/`; el ajuste es interno de `bench/general/godot.py`.
- Archivo autorizado por el usuario el 2026-12-09 («archivemos esos 4, estuve probando esta todo OK (puedes marcar y archivar)»).
