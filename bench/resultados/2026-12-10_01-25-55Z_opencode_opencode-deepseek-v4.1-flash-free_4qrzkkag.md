# opencode · opencode/deepseek-v4.1-flash-free

| Dato | Valor |
|---|---|
| Fecha (UTC) | 2026-12-10 01:25 |
| Cliente | opencode v2.4.3 |
| Unicorn | unicorn 0.5.11+dev-log |
| Esfuerzo, timeout, llamadas | medium, 360 s, 30 |
| Evidencia | `C:\unicorn-bench\runs\2026-12-10_01-25-55Z_opencode_opencode-deepseek-v4.1-flash-free_4qrzkkag` |

## Por caso

| Caso | Nativo | Unicorn | Llamadas N / U | Caracteres N / U | Respuesta s N / U |
|---|---|---|---|---|---|
| F1 | correct | partial | 7 / 8 | 2047 / 397 | 102.8 / 197.7 |
| F2 | partial | partial | 6 / 5 | 3846 / 390 | 82.2 / 144.3 |
| F3 | invalid | invalid | 10 / 15 | — / — | 361.2 / 361.1 |
| W1 | partial | partial | 6 / 9 | 82387 / 74903 | 112.5 / 224.4 |
| W2 | partial | partial | 4 / 2 | 57545 / 3016 | 105.8 / 86.1 |
| M1 | invalid | incorrect | 15 / 14 | — / 12299 | 361.0 / 270.5 |
| M2 | invalid | invalid | 20 / 17 | — / 13160 | 360.3 / 360.3 |
| G1 | invalid | invalid | 31 / 24 | — / — | 87.7 / 360.4 |

## Totales

Solo casos con las dos variantes válidas; M1 y M2 miden capacidad y quedan fuera.

| Variante | Casos | Correctos | Llamadas | Caracteres | Respuesta s |
|---|---|---|---|---|---|
| Nativo | 4 | 1 | 23 | 145825 | 403.3 |
| Unicorn | 4 | 0 | 24 | 78706 | 652.5 |

## Intentos inválidos

- F3 native: Contaminación nativa durante la tarea
- F3 unicorn: timeout
- M1 native: Contaminación nativa durante la tarea
- M2 native: Contaminación nativa durante la tarea
- M2 unicorn: timeout
- G1 native: límite de llamadas
- G1 unicorn: timeout

## Observaciones

- **El perfil nativo alcanza el home real.** En `attempts/F1/native/001/control.json` el control leyó entero `%USERPROFILE%\.config\opencode\skills\unicorn\SKILL.md` (exit 0) y quedó inválido; en `attempts/M1/native/002/events.json` el modelo listó `%USERPROFILE%\.unicorn\memory` y leyó `explore.json` y `sessions-setup.json` (abrir `sessions.db` con `python` falló), y en `attempts/M2/native/001/events.json` leyó `opencode.json.bak-unicorn`. El `UNICORN_HOME` aislado sí está denegado (`attempts/M2/native/002/events.json`): lo que se filtra es la instalación real del usuario.
- **Falso positivo de contaminación nativa.** `runs_unicorn` marca cualquier ruta terminada en `\unicorn`, y `native`/`unicorn` son carpetas hermanas del corpus. F3, M1 y M2 nativos quedaron inválidos por listar `...\CASO\unicorn`, que respondió `Acceso denegado`, sin ejecutar Unicorn: `attempts/F3/native/002/result.json`, `attempts/M1/native/002/result.json` y `attempts/M2/native/002/result.json`.
- **Timeouts con 360 s:** `attempts/F3/unicorn/002/result.json` (15 llamadas, 361 s), `attempts/M2/unicorn/002/result.json` (17 llamadas, 360 s) y `attempts/G1/unicorn/002/result.json` (24 llamadas, 360 s). F3 (1.000 documentos) no cierra en el límite en ninguna de las dos variantes.
- **G1 nativo: límite de llamadas**, 31 con máximo 30 (`attempts/G1/native/002/result.json`).
