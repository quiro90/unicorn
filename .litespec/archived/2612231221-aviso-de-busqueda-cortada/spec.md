# Aviso de búsqueda cortada

Estado del cambio: **done**: archivado el 2026-12-23 a pedido del usuario («SI hay spec lo archivas»), en la versión 0.5.21.

## Pedido y acuerdo (2026-12-23)

Hallazgo de la lectura en paralelo; el usuario aprobó corregirlo («Corregilo»). Los topes no cambian.

## Problema

- Si un tope corta una búsqueda que todavía no encontró nada, la salida dice `no results`: la IA cree que lo buscado no existe. Además suma un strike y puede llegar a `STOP:`.
- El aviso de corte dice «N lines or the time limit»: no se sabe cuál fue.
- Si se corta la búsqueda en los documentos y comprimidos que se suma a la de la herramienta real, no se avisa.

## Cambio

- `found::Cut` (`Lines(n)` o `Time(plazo)`) reemplaza los dos booleanos de `exec::Ran` y el de `found::Output`, y el `max_lines` que se pasaba a cada página solo para el mensaje.
- Una búsqueda cortada sin resultados lo dice, no suma strikes y sugiere acotar.
- El aviso nombra el tope que cortó. Lo que no es lectura dice `stopped at …`.
- El corte de la búsqueda en documentos llega a la salida.

## Aceptación

- Tests de los tres casos y la verificación de Rust en verde.
- Con el binario: una búsqueda que se queda sin tiempo no dice `no results`.

## Resultado

- Con el binario de depuración y un plazo de 5 s, sobre 27.000 archivos: `rg -l`, `rg -c` y `rg … --words` cortados dicen `search not finished: cut at the 5 s time limit …`, sin `STOP:`. Una búsqueda que terminó sigue diciendo `no results` y cuenta como antes.
- La lectura con `--words` mostraba `output cut at 0 lines` al cortarse: ahora nombra el tope.
- Sin probar: el corte con un `rg` real instalado (usa el mismo camino que `find`, que sí se probó).
