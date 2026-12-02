# 01 Pasar sin bloquear

**Estado:** done (2026-12-02).

**Resultado:** lo que no es lectura (escritura, ejecución, descarga, envío) llega a la herramienta real tal cual y su salida vuelve sin rankear, sin strike. La IA no pierde turnos por un rechazo de Unicorn.

## Contrato

- `run/tool.rs::refusal` solo rechaza `tail -f`/`-F`/`--follow` (nunca termina). Se borran los demás rechazos y lo que solo existía para ellos: `sed_refusal`, `SED_FLAGS`, `is_regex_address`, los casos de `find -delete/-exec/-fprint*` y `rg --pre/--pre-glob/--hostname-bin`, y sus tests en `writing_and_running_are_refused` (se reescribe para `tail -f` y el paso directo).
- **Detectar "no es lectura"** (nuevo, `run/tool.rs`): `sed` con `-i`/`--in-place` (y sus abreviaturas `--in…`) o un script que no sea de impresión (`A,Bp`, `/re/p`); `find` con `-delete`, `-exec`, `-execdir`, `-ok`, `-okdir`, `-fprint*`, `-fls`; `rg --pre`/`--hostname-bin`. Para esos casos: ejecutar la herramienta real sin agregar flags, y devolver stdout y stderr tal cual (con tope de líneas), sin ranking ni strike. Se reutiliza `run/exec.rs::run` (sin shell).
  - Motivo: con `sed -i` o `find -delete` la herramienta no imprime nada; rankear daría "0 resultados" y sumaría un strike falso.
  - Si la herramienta no está instalada, el motor interno no escribe: responde con un error corto que lo dice (no emula escrituras).
- **curl / iwr** (`run/web.rs`): se borra `refused` (`--data*`, `-F`, `-T`, `-X` distinto de GET/HEAD, `-K`, `--json`, y lo equivalente en `Invoke-WebRequest`). Si la llamada no es una lectura GET de una página, se ejecuta la herramienta real tal cual (`exec::locate_any("curl")`, o PowerShell para `iwr` con los valores literales de `ps_quote`) y se devuelve su salida sin procesar. Las lecturas de páginas siguen por el lector web; las descargas, por `download`.
- Se mantiene la ejecución sin shell.

## Tareas

- [x] `refusal` reducido a `tail -f`; borrar el resto del código de rechazo y su texto "read-only".
- [x] Detección de acciones que no son de lectura y ejecución directa con salida cruda (sin strike).
- [x] curl/iwr: sin `refused`; envíos y flags de escritura pasan a la herramienta real.
- [x] Tests: `sed -i` modifica el archivo en una carpeta temporal y la salida no es "0 resultados"; `find -name x -delete` borra en la carpeta temporal; `tail -f` sigue rechazado; `curl --json` arma la llamada real (test sin red: verificar los argumentos que se pasan, no la respuesta).

## Aceptación

- `unicorn sed -i 's/a/b/' f.txt` en una carpeta temporal cambia el archivo y no devuelve "no results"; el contador de strikes no sube.
- `unicorn tail -f log` responde con el aviso corto de siempre.
- `cargo test -p unicorn-core run::` en verde.

## Hecho

- `run/tool.rs`: `refusal` solo para `tail -f`; nuevo `is_direct` (find `-delete/-exec/-ok*/-fprint*/-fls`, rg `--pre/--pre-glob/--hostname-bin`, sed que no solo imprime: reutiliza `SED_FLAGS` e `is_regex_address`, ahora como detección y no como bloqueo).
- `run/real.rs::direct` (usa `exec::locate`, que descarta System32) y `run/page.rs::direct` (`-- sed ran as-is:`, stdout+stderr con tope, `-- exit code N`, `-- done, no output`). Sin herramienta: `-- error (sed): … unicorn does not emulate this`.
- `run/web.rs`: `Fetch::refused` → `sends`; `online::direct` ejecuta curl (`locate_any`) o `Invoke-WebRequest` (`real::ps_command`, valores literales) tal cual.
- Se sacó del test de inyección el caso `sed -n '1p;w pwned'` (es una escritura pedida, no una inyección de shell).

Checks: `cargo test -p unicorn-core --lib run::` 41 ok (incluye `what_is_not_a_read_runs_as_is`: `sed -i` cambia el archivo en una carpeta temporal, `find -delete` borra, `tail -f` sigue rechazado; `sending_data_goes_to_the_real_tool` con `--json`). `cargo clippy -p unicorn-core --all-targets` con y sin `--no-default-features`: sin avisos.

Docs: cli.md — Unicorn solo rechaza `tail -f`; lo que no es lectura (sed que escribe o ejecuta, find `-delete/-exec`, rg `--pre`, curl/iwr que envían) corre en la herramienta real tal cual, sin ranking ni strike, con cabecera `-- <tool> ran as-is:`.
