# Relevancia antes de los topes

Estado del cambio: **done**: archivado el 2026-12-23 a pedido del usuario («SI hay spec lo archivas»), en la versión 0.5.21.

## Pedido y acuerdo (2026-12-23)

Recortar mejor sin subir los topes. El usuario aprobó («Hacelo») elegir los archivos por relevancia antes de aplicarlos. Los topes no cambian: 20 s, 15.000 líneas y 300 archivos.

## Problema

Sobre el código de Go (12.000 archivos), `rg err . --words "http connection retry timeout"` nunca mostraba `net/http`: el motor interno lee en orden alfabético y los topes se llenaban con `cmd/` y `crypto/`. Subir a 50.000 líneas daba los mismos primeros resultados en el triple de tiempo.

## Cambio

- `Intent::promise(ruta, texto)`: cuánto promete un archivo por `--words` y `--weight`, con las mismas reglas que la relación.
- **Motor interno** (`builtin::search`): lee primero los archivos cuya ruta promete más. Decide quién entra en el tope de líneas y de tiempo.
- **Ranking** (`rank_lines`): si hay más de `max_files` archivos, pasan los que más prometen por su ruta y sus líneas encontradas.
- Sin `--words` ni `--weight` nada cambia.

## Fuera de alcance

- Leer archivos en paralelo en el motor interno, y decir en el aviso cuál de los topes se alcanzó.
- La herramienta real: si `rg` pasa las 15.000 líneas, se quedan las primeras que entrega.

## Aceptación

- La búsqueda del problema muestra `net/http` entre los primeros resultados.
- Tests de los dos puntos y la verificación completa en verde.

## Resultado (release, sin modelos Blink, equipo con otras cargas)

| Búsqueda sobre el código de Go | 0.5.20 | Árbol actual (incluye la revisión general) |
|---|---|---|
| `err`, conexiones HTTP: 5 primeros resultados | ninguno de `net/http` | los 5 de `net/http` |
| `return`, lector de zip (llega al tope) | 8,3–8,9 s | 7,2–11,8 s (la primera, en frío) |
| `err` en 3 carpetas (no llega al tope) | 2,3–3,0 s | 1,4–1,6 s |

- La primera versión sumaba 2 a 3 s en las búsquedas enormes. Ahora cada palabra se analiza una sola vez por texto y `--weight` no se calcula si no se usa.
- Los tiempos no separan cuánto aporta este cambio y cuánto la revisión general.
- En la de zip el primer resultado es el mismo, pero dos de `cmd/internal/archive` pasaron por encima de `archive/zip/reader.go`.
- `-l` sobre todo el código de Go sigue llegando a los 20 s: cambia qué se conserva, no la velocidad de lectura.
- 27 comandos sobre este repositorio dan la misma salida que la 0.5.20.
- Sin medir: con Blink activo y con un `rg` real instalado.
