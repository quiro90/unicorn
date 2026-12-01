# 04 Ejecutar la herramienta real: lectura

**Estado:** pending.

**Resultado:** leer con Unicorn es leer con las herramientas de siempre. Con `--words`, en lugar del archivo entero vienen solo las partes que responden.

## Contrato

- **Lista blanca:** `cat`, `head`, `tail`, `sed`, `Get-Content` (también `gc`, `type`). Mismo flujo que el paso 03: sacar palabras reservadas, ejecutar sin shell, leer la salida (contenido), analizar.
- **`sed` es de solo lectura:** se acepta `sed -n '…p'`; `-i`, `s///` o cualquier comando que escriba se rechaza con `NOTE: unicorn is read-only`. `Get-Content` igual: nada de `Set-Content`/`Add-Content`.
- **Respaldo interno** (Windows sin `cat`/`head`/`tail`/`sed`): `cat`, `cat -n`, `head -n N`/`-N`, `tail -n N`/`-n +N`, `sed -n 'A,Bp'`/`'Ap'`/`'A,$p'`, `Get-Content -TotalCount N`/`-Tail N`. Son triviales.
- **Atajos propios** (no existen en ninguna herramienta; los resuelve Unicorn antes de ejecutar, si el archivo con ese nombre literal no existe):
  - `ARCHIVO:A-B` o `ARCHIVO:A`: un rango o una línea, como citan los modelos;
  - `ARCHIVO#nombre`: la definición entera de `nombre` (función, tipo, constante), con el patrón de `definition.rs`.
- **Sin `--words` ni `--weight`:** la salida de la herramienta tal cual, con el tope total. Si se corta, lo dice y sugiere un rango (`-- cut at line 240 of 1200; use sed -n '240,400p' FILE`).
- **Con `--words`:** las secciones o bloques del contenido que responden, en su orden original, en el formato de 2 niveles. Nivel 1 con el contenido; nivel 2 con los títulos o firmas de las otras secciones y su `ARCHIVO:A-B`, para pedir otra. Se reutiliza el ranking por secciones del `read` actual.
- Binarios o archivos enormes: se avisa en una línea, como hoy.

## Tareas

- [ ] Lista blanca de lectura con el flujo del paso 03.
- [ ] Rechazo de escritura en `sed` y cmdlets.
- [ ] Respaldo interno de las formas comunes.
- [ ] Atajos `:A-B` y `#nombre`.
- [ ] Extracción con `--words`.
- [ ] Tests contra las herramientas reales en el fixture y con el respaldo.

## Aceptación

- Sin `--words`, la salida coincide con la de la herramienta real (salvo el tope).
- `ARCHIVO#nombre` devuelve la definición completa en los casos de q01/q02 (`llama_decode`, `GGML_MAX_DIMS`).
