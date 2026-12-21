# 01 · Búsqueda y lectura ordenada y clara

Requiere: 00 (valor por defecto de `run.max_lines`, que menciona su texto).

## Resultado

En Avanzado › Búsqueda y lectura los grupos aparecen así, sin repetidos: Salida → Anexos → Prioridad por tipo de archivo → Exclusiones → Búsquedas sin resultado → Motor semántico → Ejecución. «Memoria de sesiones» (recall) y «often used with» ya no están acá: pasan a la pestaña Memoria en el paso 02.

## Cambios

- `crates/unicorn-core/src/config.rs` `BOUNDS`:
  - `output.massive_trigger` y `output.massive_factor` justo después de `output.total_tokens`.
  - `search.max_files` pasa al grupo `run`.
  - Orden de grupos en `search`: `output`, `extras`, `noise`, (exclusiones al final, en `catalog`), `strikes`, `semantic`, `run`. Como `catalog` agrega `search.exclude` al final, se mueve para que quede después de `noise`. Supuesto: alcanza con insertarlo en ese lugar en `catalog`; si no, se ordena por grupo.
  - Test nuevo: en el catálogo, cada par (tab, grupo) es un solo bloque seguido.
- `installer/frontend/src/views/Advanced.svelte` (`groups` y `texts`):
  - Grupo `noise`: «Prioridad por tipo de archivo» / «Priority by file type».
  - Grupo `run`: «Ejecución» / «Execution» se queda; los textos dicen que es la herramienta que corre Unicorn.

## Textos (es; el inglés se traduce igual de corto)

| Clave | Título | Descripción |
|---|---|---|
| `search.test_weight` | Peso de los tests | Cuánto pesan los archivos de tests de tu proyecto (por ejemplo `foo_test.rs`) frente al resto del código. 1 = igual; menos, aparecen más abajo. |
| `search.noise_weight` | Peso de archivos generados | Archivos que no se escriben a mano: generados, de terceros (vendor) y lockfiles. 1 = igual que el resto. |
| `search.docs_weight` | Peso de la documentación | Cuánto pesan README y `.md` cuando buscás código. 1 = igual que el código. |
| `search.omit_unrelated_from` | Ocultar lo que no tiene relación | Si al menos esta cantidad de archivos no contiene ninguna de las palabras buscadas, se ocultan. Más alto, se oculta menos. |
| `search.max_files` | Archivos que se ordenan | Cuántos archivos se ordenan por relevancia; el resto queda en el orden de la herramienta. Más es más preciso y más lento. |
| `run.max_lines` | Líneas que se analizan | Cuántas líneas de la salida de rg, find o ls analiza Unicorn antes de ordenar. No es lo que recibe el agente: eso lo deciden los topes de Salida. Si se pasa, avisa para acotar la búsqueda. |
| `run.timeout_secs` | Tiempo de la herramienta | Segundos que puede tardar rg, find o ls antes de cortarse; se usa lo leído hasta ahí. |

Los demás textos de la pestaña no cambian.

## Tareas

- [x] Reordenar `BOUNDS` y `catalog`; test de grupos seguidos.
- [x] Textos y nombres de grupo en `Advanced.svelte`.
- [x] `.litespec/docs/instalador.md`: el orden de grupos lo da `BOUNDS`.

## Implementación

- `Config::numbers` sigue el mismo orden que `BOUNDS` (un test ya lo exigía); el índice de `search.test_weight` en `every_number_has_a_bound_and_the_defaults_fit` pasó de 8 a 7.
- `catalog` inserta `search.exclude` después del último `noise`. Test nuevo: `each_group_of_the_catalog_is_one_block` (además comprueba que las exclusiones siguen a `omit_unrelated_from`).
- El texto de `run.max_lines` no menciona el número, así que no depende de la decisión del paso 00.
- Verificación: `cargo test -p unicorn-core config` (20 pasan), `npm run check` (0 errores).

Docs: instalador.md — el orden de `config::BOUNDS` es el orden en pantalla y cada grupo va en un solo bloque (test `each_group_of_the_catalog_is_one_block`); «Ruido y relevancia» pasó a llamarse «Prioridad por tipo de archivo» y `search.max_files` está en Ejecución.

## Aceptación

- `cargo test -p unicorn-core config` pasa (incluye el test de grupos seguidos).
- `npm run check` pasa; en el Manager, Búsqueda y lectura muestra los grupos en el orden de arriba y «Salida» una sola vez (lo verifica el usuario).
