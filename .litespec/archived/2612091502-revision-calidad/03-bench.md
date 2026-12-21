# 03 Bench: aislamiento nativo, portabilidad y duplicación

## Resultado

El perfil nativo no puede leer ni escribir el almacén de Unicorn. La suite corre en Linux y macOS sin un intérprete de Windows. La regla de contaminación y la detección de denegación no dan falsos resultados. Las rutas del sandbox se arman en un solo lugar.

## Hallazgos y decisiones locales

- **Aislamiento nativo:**
  - `profiles.py:187` deniega `unicorn_home` en la variante nativa, pero `run.filesystem_override` (`run.py:99-106`) vuelve a escribir la misma clave como `write`. Con el separador del sistema son la misma ruta y gana `write`.
  - Decisión: `filesystem_override` no abre `UNICORN_HOME` ni `models` si el perfil ya los niega (el nativo). Así no hace falta pasarle la variante ni tocar sus cinco llamadas.
- **Intérprete:**
  - `clients.shell` (`clients.py:66-72`) usa `shutil.which('powershell')` y fuera de Windows cae en `cmd.exe`.
  - Decisión: en Windows, `Path(os.environ['SystemRoot'], 'System32', 'WindowsPowerShell', 'v1.0', 'powershell.exe')`; en el resto, `None`, y la config de OpenCode no lleva `shell`.
  - Su test (`test_general.py:259`) se salta fuera de Windows.
- **Contaminación** (`run.py:295-297`): `unicorn` cuenta solo en posición de comando: al inicio, después de `;`, `|` o `&`, o como ruta a un ejecutable. Se agrega un test con `-match 'unicorn'`. `SKILL\.md` se busca en el comando, no en la salida.
- **Denegación** (`run.py:33`): `ACCESS_ERROR` suma `os error 13` y `Permission denied`.
- **Directorio de caso en escritura en un solo lugar:**
  - Hoy está en `profiles.py:194` y en `clients.py:62`.
  - Queda en `profiles.prepare`, que aplica a todos los agentes. Se quita de `clients.filesystem_permissions` y su test pasa a leer la tabla del perfil.
- **`sandbox_path(p)`** (nuevo, `profiles.py`): devuelve `str(Path(p).resolve())`. Lo usan `profiles.py`, `clients.py` y `run.filesystem_override` (hoy `str(home)` sin `resolve`).
- **`corpus_problem(workspace, expected)`** (nuevo, `run.py`): devuelve el mensaje o `None`. Reemplaza la copia de `run.py:546-549` y `:647-650`.
- **`clean.py:18`:** antes de borrar, exige `run.parent == work_root / 'runs'`.
- **`client_events.py:163-173`:**
  - Test del caso sin el nivel pedido ni `default`.
  - El texto de `effort_reason` dice qué nivel se aplicó.
- **`godot.py`:**
  - Los literales se buscan con la misma regex por variable que las constantes (`:66`).
  - La constante exige `static const String` (`:69`).
  - Test de una asignación cruzada, que se rechaza.
- **Comentarios:** `profiles.py:236` con la disposición real (`raíz/profiles/<corrida>/<caso>/<variante>`); `run.py:54`, «raíces concedidas propias».

## Tareas

- [x] `filesystem_override` respeta la negación del perfil; test que lee el override nativo final (sin `UNICORN_HOME`).
- [x] `clients.shell` portable y test con `skipUnless`.
- [x] Contaminación y `ACCESS_ERROR` con sus tests.
- [x] Directorio de caso en un solo lugar; `sandbox_path`; `corpus_problem` con un test del cableado del runner.
- [x] `clean.py`, `client_events.py`, `godot.py` y comentarios, con sus tests.
- [x] Docs: `bench/general/README.md` (permisos del perfil nativo, intérprete fuera de Windows).

## Aceptación

- El override nativo no contiene la ruta de `UNICORN_HOME`; el de `unicorn` la tiene en `write`.
- `run.native_contamination` (o el nombre actual de la regla) con `Get-ChildItem env: | Where-Object Name -match 'unicorn'` → no contamina; con `unicorn cat x` → contamina.
- `refused` con `Permission denied (os error 13)` → `True`.
- `godot.reference` con `audio_driver = "headless"; display_driver = "Dummy"` → `ValueError`.
- Requerido: `python -m unittest discover -s bench/general` (~4 min; preguntar antes de correrlo).

## Resultados

- `profiles.sandbox_path` arma todas las rutas del perfil, del cliente y del override. El perfil nativo niega `UNICORN_HOME` y `run.filesystem_override` respeta esa negación; el de Unicorn lo abre en escritura.
- `clients.shell`: el PowerShell del sistema (`SystemRoot`) en Windows; `None` en el resto, y la config de OpenCode no lleva `shell`. `clients.filesystem_permissions` ya no recibe ni abre el caso: lo concede el perfil para todos.
- `run.runs_unicorn` (posición de comando o ruta del ejecutable; la comilla de cierre solo si abrió) y `SKILL.md` buscado en lo pedido, no en la salida. `ACCESS_ERROR` suma `os error 13` y `Permission denied`. `run.corpus_problem` reemplaza las dos copias.
- `clean.py` exige `run.parent == work_root/runs`; `effort_reason` nombra el nivel aplicado; `godot.assigns` exige la variable en el literal y `static const String` en la constante. Comentarios de `profiles.py` y `run.roots` al día. README: permisos del caso, intérprete fuera de Windows y almacén nativo.
- Tests: nuevos `test_client_permissions_add_only_its_own_state`, `test_native_session_keeps_the_unicorn_store_closed` y `test_refuse_a_manifest_that_points_to_another_root`; ampliados godot (cruzado), esfuerzo (ni pedido ni `default`), denegación (`os error 13`), contaminación (`-match 'unicorn'`, `SKILL.md` en la salida) y corpus (`corpus_problem`). El test del intérprete se salta fuera de Windows.
- Checks: 12 tests de `test_general` tocados más `test_clean`: OK. La suite completa del bench no se corrió: el usuario la sacó del alcance.

Docs: bench/general/README.md — caso en escritura desde el perfil para todos; intérprete fijo solo en Windows; el perfil nativo niega `UNICORN_HOME` y la sesión no lo reabre.
