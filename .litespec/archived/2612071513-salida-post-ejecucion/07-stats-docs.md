# 07 · Estadísticas y documentación

Requiere: 05, 06

## Resultado

- `unicorn stats` y la vista del Manager muestran cuántas salidas se redujeron después de ejecutar, en qué nivel (ruido, agrupación, ranking) y los tokens ahorrados (original menos reducida).
- La documentación viva describe el flujo post-ejecución.

## Tareas

- [ ] Evento de estadísticas en el hook `post-tool` (sin el contenido de la salida: solo tamaños y nivel).
- [ ] `stats` y la vista de Estadísticas con la fila nueva.
- [ ] [hook.md](../../docs/hook.md): sección `post-tool` con la tabla de agentes y lo que queda afuera.
- [ ] [cli.md](../../docs/cli.md) o [busqueda.md](../../docs/busqueda.md): `run/after.rs`, niveles y regla de confianza.
- [ ] [estado.md](../../docs/estado.md): la carpeta de salidas completas y su limpieza.
- [ ] [instalador.md](../../docs/instalador.md): el evento post y los clientes nuevos, si los hay.
- [ ] README, si cambia la lista de agentes con hook.

## Aceptación

- Verificación global de `AGENTS.md`.
- Usuario (manual): en Claude Code, un `foreach` con `Get-ChildItem -Recurse` sobre el repo llega reducido; `unicorn stats` lo cuenta.

Docs: este paso.
