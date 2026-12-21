# build: el aviso de `target/` no corta la compilación y `.ps1` en UTF-8 con BOM

Estado del cambio: **done** (2026-12-09).

## Objetivo

Dos problemas que comparten `unicorn_build.ps1` y `unicorn_build.sh`, encontrados al compararlos:
1. El aviso de `target/` de más de 10 GB (`Assert-TargetSize`, `check_target_size`) corre al final de una compilación que ya terminó bien. Si otro `cargo` borra archivos de `target/` mientras se mide, `du` falla y `set -euo pipefail` corta el `.sh` (pasó al probar dev-log); en `.ps1`, leer el tamaño de un archivo que ya no existe lanza una excepción y `$ErrorActionPreference = 'Stop'` corta igual.
2. El comentario de `.ps1` dice «Se guarda con BOM», pero el archivo está en Windows-1252 sin BOM. Hoy anda (5.1 lo lee como ANSI), pero quien lo edite en UTF-8 sin BOM, creyendo el comentario, rompe los acentos de la ayuda en 5.1.

Fuera de alcance: las diferencias menores entre los scripts (`.zip` en `.ps1` y `.tar.gz` en `.sh` desde Git Bash, el mensaje cuando falla una herramienta, KB o MB en el resumen).

## Pedido y acuerdo (Explore confirmado, 2026-12-09)

- El usuario pidió comparar los scripts y, con el diagnóstico, «ok arreglalo, ojo hoy compila bien, con cuidado porfa». Implementación autorizada; archivo no autorizado.
- Decisión: el aviso es solo informativo. Si no se puede medir, no avisa y el script sigue, igual en los dos scripts.
- Continuidad: `preserve` todo lo demás de los scripts (flags, pasos, salida, códigos de salida). `replace` la codificación de `.ps1`: Windows-1252 pasa a UTF-8 con BOM, con el mismo texto y los mismos finales de línea. Compatibilidad `required`: Windows PowerShell 5.1 y pwsh 7.

## Paso único

Tareas:
- [x] `.sh` `check_target_size`: si `du` falla, vuelve sin avisar.
- [x] `.ps1` `Assert-TargetSize`: la medición en `try`/`catch`, y si falla vuelve sin avisar; usa los tamaños que ya trae la enumeración (`DirectoryInfo.EnumerateFiles`), sin leer cada archivo de nuevo.
- [x] `.ps1` a UTF-8 con BOM, mismo contenido y mismos finales de línea.

Aceptación:
- Medición que falla: en `.sh`, un `du` falso que sale con 1 hace volver a `check_target_size` con 0 y sin aviso. En `.ps1`, la función con un `$target` que no se puede enumerar vuelve sin error.
- `--help` en PowerShell 5.1 muestra los acentos bien.
- `./unicorn_build.ps1 --core` (5.1) y `./unicorn_build.sh --core` compilan como antes y dejan `out/unicorn` de release.

Resultado (2026-12-09):
- `.sh`: `du … 2>/dev/null | cut -f1` con `|| return 0`, y vuelve también si la salida no es un número. Con un `du` falso: sale con 1 → sigue sin avisar (estado 0); informa 20 GB → avisa y sigue; da texto → sigue. Con el `du` real → sigue.
- `.ps1`: `DirectoryInfo.EnumerateFiles` dentro de `try`/`catch { return }`. En 5.1, con la función sacada del script: un `$target` que es un archivo (la enumeración falla) → sigue; carpeta chica o inexistente → sigue. Con el `target/` real recorre 7210 archivos (4,46 GB) sin caer en el `catch`.
- `.ps1` en UTF-8 con BOM: mismo texto que antes (comparado contra la copia en Windows-1252), mismos finales LF. La versión commiteada ya estaba en Windows-1252: el comentario era incorrecto desde antes.
- Compilación: `.\unicorn_build.ps1 --core` con Windows PowerShell 5.1 → ok (6 min 39 s, recompiló la release); `./unicorn_build.sh --core` → ok; `out/unicorn.exe --version` = `unicorn 0.5.10`. `--help` con acentos correctos en 5.1 y pwsh 7.7.1; `--package --debug` sigue rechazado (sale con 1).

Docs: none — los scripts documentan el aviso en su `--help` y en `instalador.md` («avisan si `target/` pasa de 10 GB»), que sigue siendo cierto; la codificación es un detalle del archivo, explicado en su cabecera.

## Cierre (2026-12-09)

- Archivo autorizado por el usuario («Sí, archivalo»). Verificación: la de Resultado (fallas simuladas en los dos scripts, `--core` con 5.1 y bash, `--help` en 5.1 y pwsh 7). Sin pendientes ni docs por actualizar.
