# 03 Ejecutar la herramienta real: búsqueda y archivos

**Estado:** pending.

**Resultado:** `unicorn rg|grep|find|ls|Select-String|Get-ChildItem …` ejecuta la herramienta real con los argumentos de la IA, lee su salida y se la pasa al análisis del paso 02. Si la herramienta no está, responde el motor interno.

## Contrato

### Flujo

1. **Reconocer el comando:** el primer argumento después de `unicorn` está en la lista blanca:

   | Familia | Comandos |
   |---|---|
   | Buscar contenido | `rg`, `grep`, `Select-String` (también `sls`) |
   | Buscar archivos | `find`, `ls`, `Get-ChildItem` (también `gci`, `dir`) |

   Uno que no esté en la lista no se ejecuta: `NOTE: <comando> is not supported; use rg, grep, find…`.
2. **Sacar las palabras reservadas:** `--words` y `--weight` con su valor, estén donde estén. Ninguna herramienta de la lista tiene flags con esos nombres. El resto de los argumentos **no se toca ni se valida**: la herramienta los interpreta.
3. **Ejecutar sin shell:** el programa se lanza directamente con sus argumentos (sin `sh -c` ni `cmd /c`), así que `;`, `|`, `&&` o `$( )` no hacen nada. Solo lectura: se rechazan los flags que escriben o ejecutan (`find -delete`, `find -exec`, `rg --pre`, `-Force` en cmdlets que escriben…).
4. **Leer la salida** según la herramienta y los flags que cambian su formato:

   | Salida | Cuándo | Se normaliza como |
   |---|---|---|
   | `ruta:línea:texto` | `rg`, `grep -n`, `Select-String` | líneas |
   | `ruta-línea-texto` y `--` | contexto `-A/-B/-C` | líneas de contexto (se agrupan con su coincidencia) |
   | `texto` sin ruta | `grep` sobre un solo archivo sin `-H` | líneas (con la ruta del argumento) |
   | rutas | `-l`, `--files`, `find`, `ls`, `Get-ChildItem` | archivos |
   | `ruta:n` | `-c` | conteos |

   Unicorn agrega los flags mínimos para que la salida sea legible y estable (`rg -n --no-heading --with-filename`, `grep -H -n`, `Get-ChildItem` con `-Name` o `FullName`), sin cambiar lo que pidió la IA. Unicorn ya tiene un lector de este formato en `bench/volume.py` (`rg_args`, `grep_located`), como referencia.
5. **Errores de la herramienta** (flag inválido, ruta que no existe): se devuelven tal cual, con `STATUS: error`. No cuentan como strike.
6. **Analizar y devolver** (paso 02).

### Respaldo: la herramienta no está

- `rg` no instalado: el motor interno (crates de ripgrep: `grep-regex`, `grep-searcher`, `ignore`, `globset`) con los flags comunes (`-i`, `-w`, `-F`, `-g`, `-t`, `-l`, `-c`, `-A/-B/-C`, `--files`).
- `grep` no existe (Windows sin Git Bash): se traducen sus flags comunes a la búsqueda interna (`-r`, `-n`, `-i`, `-w`, `-F`, `-E`, `-l`, `-c`, `--include`, `--exclude`).
- `find` en Windows es otro programa (`find.exe` busca texto): se usa el `find` de Git si está; si no, se traducen `-name`, `-iname`, `-path`, `-type`, `-maxdepth` a la búsqueda interna de archivos (`files.rs`).
- Un flag que el respaldo no entiende: se ignora con `NOTE: <flag> ignored (built-in <herramienta>)`.

### PowerShell

- `Select-String` y `Get-ChildItem` se ejecutan con `pwsh -NoProfile -NonInteractive -Command`, armando el comando con los argumentos escapados uno por uno (nunca concatenando texto de la IA en un script).
- Arrancar PowerShell cuesta 300–500 ms: si los parámetros son simples (`-Pattern`, `-Path`, `-Recurse`, `-Filter`, `-Include`, `-SimpleMatch`, `-CaseSensitive`), se resuelven con el motor interno.
- Lo que va después de un `|` lo resuelve la shell de la IA, no Unicorn. Unicorn devuelve texto, no objetos.

## Tareas

- [ ] Lista blanca, extracción de palabras reservadas y ejecución sin shell, con tope de líneas y de tiempo.
- [ ] Rechazo de flags que escriben o ejecutan.
- [ ] Lectores de salida por formato.
- [ ] Respaldo interno para `rg`, `grep` y `find`.
- [ ] PowerShell: ejecución segura y respaldo interno de los casos simples.
- [ ] Tests: con la herramienta y sin ella (respaldo), mismo conjunto de resultados en el fixture; inyección (`; rm`, `$(…)`, `|`) sin efecto.

## Aceptación

- Las consultas reales del bench (`bench/grep-queries.json`, traducidas a `unicorn rg`/`grep`) corren y devuelven la evidencia que encuentra la herramienta sola, mejor ordenada.
- Con y sin `rg` instalado, el mismo conjunto de resultados para los flags comunes.
- Ningún argumento de la IA llega a una shell.
