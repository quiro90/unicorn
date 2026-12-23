# Lectura en paralelo en el motor interno

Estado del cambio: **done**: archivado el 2026-12-23 a pedido del usuario («SI hay spec lo archivas»), en la versión 0.5.21. La aceptación de los 20 s quedó cumplida a medias (ver Resultado): se informó al usuario antes de archivar y pasó a Pendientes en `docs/index.md`.

## Pedido y acuerdo (2026-12-23)

Sigue a [relevancia-antes-de-los-topes](../2612231221-relevancia-antes-de-los-topes/spec.md). El usuario aprobó («segui con esa mejora») que el motor interno, el que responde cuando no hay `rg`, lea varios archivos a la vez. Los topes no cambian.

## Problema

Sobre el código de Go (12.000 archivos), `rg -l` llega a los 20 s sin terminar. Unos 3 s son recorrer las carpetas; el resto, leer de a un archivo: cerca de 17 ms cada uno la primera vez y 1 ms las siguientes.

## Cambio (`run/builtin/search.rs`)

- Los archivos se leen y se buscan en lotes con `rayon`, que ya era una dependencia. Los resultados se juntan en el orden de lectura: la salida y el corte por líneas son los mismos que leyendo de a uno.
- Lo que está dentro de un comprimido se lee de a uno y junto con el resto de ese comprimido: un tar o un 7z se descomprime entero y solo se recuerda el último (`content/archive.rs`).
- El recorrido de carpetas también es en paralelo, y ya no pide el tamaño de cada archivo, que solo importa en un comprimido.

## Fuera de alcance

- `find`, `ls` y `Get-ChildItem` del motor interno, y la herramienta real.

## Aceptación

- Misma salida que antes en búsquedas que no llegan al tope de tiempo.
- `rg -l` sobre el código de Go termina antes de los 20 s.
- La verificación de Rust en verde.

## Resultado (release, sin modelos Blink, 12 hilos, equipo con otras cargas)

«Antes» es el árbol con [relevancia-antes-de-los-topes](../2612231221-relevancia-antes-de-los-topes/spec.md) y sin este cambio.

| Búsqueda sobre el código de Go | Antes | Ahora |
|---|---|---|
| Listar los 12.000 archivos (`rg --files`) | 2,0–2,2 s | 0,3–0,4 s |
| Leer todo (`rg -l`), con la caché caliente, una corrida por versión | 13,9 s | 2,1 s |
| `err` con palabras, llega a las 15.000 líneas | 8,3–9,3 s | 5,8–6,9 s |
| Primera lectura de 3 carpetas recién copiadas (3.000 archivos), 3 corridas por versión alternadas | cortada a los 20 s en las 3 | 7,9–12,0 s |
| Búsquedas chicas | 0,2–2,0 s | 0,2–1,5 s |

- **La aceptación se cumple a medias:** `rg -l` sobre todo el código de Go solo terminó antes de los 20 s con la caché caliente. En la corrida anterior, cada versión se cortó a los 20 s. Se sospecha del antivirus, que revisa cada archivo al abrirlo; no se comprobó.
- 27 comandos sobre este repositorio y las búsquedas de la tabla que no corta el tiempo dan la misma salida.
- El anexo `-- related:` puede variar entre corridas por su plazo de 400 ms. Ya pasaba antes de este cambio (4 de 26 corridas antes, 2 de 26 ahora).
- **Encontrado:** si el tiempo corta una búsqueda que todavía no encontró nada, la salida decía `no results` sin avisar del corte. Ya pasaba antes de este cambio; se corrigió en [aviso-de-busqueda-cortada](../2612231221-aviso-de-busqueda-cortada/spec.md).
- Sin medir: Linux, macOS y con Blink activo.
