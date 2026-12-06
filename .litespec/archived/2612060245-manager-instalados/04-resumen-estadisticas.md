# 04 · Resumen y Estadísticas sin placeholders

## Resultado

**Resumen** (`views/Home.svelte`):
- El cuadro falso «Actividad por día» (`Home.svelte:43-46`) se reemplaza por **Uso**, que tiene:
  - la barra de tokens evitados frente a entregados, el mismo `split` de `Stats.svelte`;
  - una línea con consultas, tiempo medio y caché;
  - un enlace a Estadísticas.

  Si `stats.available` es falso, la tarjeta no aparece y «Estado de instalación» ocupa el ancho.
- «Estado de instalación» suma la fila **Memoria de sesiones**:
  - activa: «Activa · llama-server b<build> · <aceleración>», y lleva a Memorias;
  - apagada: «Apagada», y lleva a Memorias para activarla.
- La fila de los Blink lleva a `installed`.

**Estadísticas** (`views/Stats.svelte:92-101`): se quitan «Actividad por día» y «Actividad por agente». El comentario del encabezado se ajusta para no mencionar lo que está en gris.

## Prerrequisito

- Página `installed` (paso 02).
- `SessionsStatus.Engine` (paso 01).
- La fila de Memorias abre la pestaña Sesiones si la vista lo permite. Si no, abre Memorias en su pestaña por defecto: **supuesto**, se confirma al aplicar.

## Tareas

- [x] Home: reemplazar el cuadro por la tarjeta Uso, agregar la fila Memoria de sesiones y actualizar el enlace a Instalados.
- [x] Stats: quitar los dos cuadros «Próximamente».
- [x] Quitar el CSS `.soon-box` y `.soon-tag` de `app.css` si ya no se usa en ningún lado.
- [x] Docs: [instalador.md](../../docs/instalador.md) › Flujo y Resumen, si mencionan esos cuadros. [index.md](../../docs/index.md) › Pendientes, si lista el historial por día.

## Aceptación y verificación

- `grep -rn "Próximamente\|soon-" installer/frontend/src` no devuelve nada.
- `npm run check` y `npm run build`.
- Verificación completa de AGENTS.md: Rust (`fmt`, `clippy`, `test`), frontend y Go.
- Manual: Home sin estadísticas no muestra la tarjeta Uso, y con estadísticas muestra la barra.

## Resultado de la aplicación (2026-12-05)

- Home:
  - tarjeta **Uso** (barra de tokens evitados, consultas, tiempo medio y caché), que se oculta sin estadísticas; en ese caso, `.grid.one` deja «Estado de instalación» a todo el ancho;
  - fila **Memoria de sesiones**, que abre Memorias › Sesiones con `app.go('memory', 'sessions')`. El supuesto quedó resuelto: sí abre la pestaña;
  - el enlace de los Blink va a Instalados.
- Stats: se quitaron los dos cuadros «Próximamente».
- **Fuera de lo previsto, mismo criterio:** Configuración tenía dos filas «Próximamente» (Actualizaciones y Avisar versión nueva), que también se quitaron. `.soon-box` y `.soon-tag` se borraron de `app.css`.
- Docs actualizados: instalador.md (Instalados, Sesiones, Resumen, servicio, código, Sin verificar), README.md y README.ES.md (párrafo del Manager).
- Checks:
  - `grep "Próximamente|soon-"` vacío;
  - `npm run check` y `npm run build` ok;
  - `cargo fmt --all --check` ok;
  - Go completo ok;
  - `cargo clippy` sin avisos y `cargo test --workspace` ok (458 tests).

Docs: instalador. El Resumen no muestra funciones que no existen. Uso solo aparece con `stats.json`.
