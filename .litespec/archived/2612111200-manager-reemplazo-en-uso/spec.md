# Manager: reemplazar ejecutables en uso

Estado del cambio: **done** (2026-12-11).

## Pedido y acuerdo (2026-12-11)

Pedido: «hay que hacer una mejora urgente en el installer (cuando verifica para actualizar), intenta suplantar el "unicorn-manager" viejo, pero muchas veces está en uso y ocupado o al menos su "unicorn.exe"». El usuario propuso esperar a que el proceso esté inactivo, terminarlo y relanzarlo.

Acuerdo: no se mata nada. En Windows un ejecutable en uso no se puede pisar ni borrar, pero sí renombrar. El binario viejo se aparta como `.old` y el nuevo queda con el nombre de siempre. Los procesos que ya corrían terminan con la versión vieja y los que arrancan después usan la nueva. Los `.old` se borran solos, sin avisos ni interrupciones: «esos borrados no deben alertar, se borran o no… pero sin interrupciones… debe quedar un flujo limpio». Tampoco deben acumularse aunque el usuario nunca entre a `<home>/bin`.

Autorizaciones: implementación autorizada el 2026-12-11. Archivo autorizado el 2026-12-11 («esta OK en principio parece OK archiva spec marca todo OK»).

## Alcance

- `installer/` (Go): `installBinary`, `copySelf`, arranque del Manager (`main.go`) y un modo oculto de limpieza.
- **Fuera de alcance:** terminar procesos de `unicorn` o del Manager viejo, relanzar el Manager viejo, Rust, frontend.

## Comportamiento

1. **Reemplazo** (`replaceExecutable`, en todos los sistemas): si el destino existe, se renombra a `<nombre>.old` (o `<nombre>.old-N` si ese nombre está ocupado) y se escribe el nuevo de forma atómica. Si la escritura falla, se intenta devolver el viejo a su nombre. Después se intenta borrar el `.old`. Fuera de Windows ese borrado siempre funciona.
2. **Limpieza** (`removeOldExecutables`): borra en `<home>/bin` todo `*.old` y `*.old-*`. Un borrado que falla (archivo en uso) se ignora sin aviso. Devuelve cuántos quedaron.
3. **Cuándo se limpia, siempre en silencio:**
   - Al arrancar el Manager, tanto con ventana como con `--sessions` (la tarea programada).
   - Al instalar o actualizar, después de escribir los binarios. Antes no hace falta: `freeOldName` esquiva los `.old` ocupados.
   - Si después de instalar quedó algún `.old`, se lanza con `startDetached` (oculto, prioridad baja, sobrevive al cierre del Manager que actualizó) el Manager de `<home>/bin` con `--cleanup-old`. Reintenta cada 30 segundos y termina cuando no queda ninguno, o a las 24 horas.
4. **Desinstalación:** sin cambios. Los `.old` están dentro de `<home>/bin` y se borran con la carpeta.

## Aceptación

- `cd installer && gofmt -l . && go vet ./... && go test ./...` sin errores.
- Tests: reemplazo con destino existente y sin él, nombres `.old-N` ocupados, restauración si la escritura falla, limpieza que borra solo `*.old`/`*.old-*`, instalación que lanza el limpiador solo si quedaron `.old`, y bucle del limpiador que termina al vaciarse.
- Prueba en Windows (la hace el usuario): con un Manager instalado abierto y un `unicorn.exe` corriendo, actualizar desde un Manager descargado. La actualización termina sin error y los `.old` desaparecen cuando esos procesos terminan.
- Pendiente de medir: nada (no afecta rendimiento de búsqueda).
- **Verificado** (2026-12-11):
  - `go vet ./...` ok (también `GOOS=linux` y `GOOS=darwin` con `-tags purego`); `go test -count=1 ./...` ok; `gofmt -l` vacío en los archivos del cambio.
  - Revisión de código limpio aplicada: `replaceExecutable` recibe un `io.Reader`, el limpiador reutiliza `startDetached`, sin limpieza previa redundante, y `--cleanup-old` no limpia dos veces al arrancar.
  - Comprobación manual del sistema en Windows 11, con una copia de `PING.EXE` corriendo como `unicorn.exe`: pisarlo y borrarlo fallan; renombrarlo a `.old` y escribir el nuevo funciona; borrar el `.old` falla mientras corre y funciona cuando termina.
  - Prueba en la app: el usuario la dio por buena en principio el 2026-12-11 y seguirá probando con la release 0.5.14.
- Un limpiador que no se pudo lanzar no se reporta: el próximo arranque del Manager reintenta la limpieza.
