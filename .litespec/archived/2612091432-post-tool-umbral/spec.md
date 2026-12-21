# Post-tool: reordenar lo chico, achicar con los topes del usuario y captar salidas mixtas

Estado del cambio: **done** (2026-12-09). Pedido por el usuario el 2026-12-09 tras revisar comandos que escapan del hook: que el post-tool ordene también salidas chicas, que respete la configuración de salida del usuario y que capte salidas mixtas.

## Objetivo y alcance

- **Objetivo observable:** el post-tool reordena por relevancia toda salida de coincidencias o rutas que entiende, aunque sea chica, sin sumarle ni quitarle líneas. Desde `output.after_trigger` × `output.total_tokens` (1,2 por defecto, configurable en Avanzado) la achica con los mismos topes de una respuesta de Unicorn, incluido el de salida masiva. También actúa cuando solo una parte de la salida tiene esa forma.
- **Alcance:** `run/after.rs`, `config/` (`Output`, capas, catálogo y validación), Avanzado del Manager (`Advanced.svelte`, `advanced.go`, bindings) y las notas `hook.md`, `cli.md` e `instalador.md`.
- **Fuera de alcance:** el pre-tool (pipes de filtro como `| grep -v`, cadenas con partes que no son lectura), las lecturas de archivos con scripts (`print(open(...))`) y la web.

## Hallazgos verificados (explore, 2026-12-09)

- El post-tool actuaba desde 2 × `total_tokens` (`LARGE_FACTOR`) y exigía ahorrar un tercio (`MIN_SAVING`), ambas constantes de `run/after.rs`, fuera de `unicorn.toml` y del Manager. Una salida mediana llegaba tal cual y una de 1,1 × nunca se tocaba.
- `shape` exigía que el 90 % de las líneas fueran `archivo:línea:texto` o rutas; un script con encabezados o `sed` junto a un `grep` quedaba afuera.
- Debajo del tope, el formato de `unicorn rg` (extractos de los mejores) puede pesar más que la salida original: por eso lo chico solo se reordena.
- Dos comandos que parecían escapes (`cd …; sed …; sed …` y `cd …; grep …; ls … | head`) sí los reescribió el pre-tool: el transcript de Claude Code guarda el comando original y la reescritura queda en el adjunto `hook_success` (`updatedInput`).

## Decisiones

- **Una clave nueva**, `output.after_trigger` (1,2; de 1 a 2,5 de a 0,1). `Output::after_budget`: `None` hasta el disparador (reordenar); si no, `massive_budget(total_tokens, raw)`, el mismo tope de una respuesta, con la configuración de salida masiva del usuario sin excepciones.
- **Reordenar** (`after::reorder`): las mismas líneas; los archivos por relevancia (coincidencias con `analyze::rank_lines`, rutas con `rank_paths` si el tema separa), las líneas de cada archivo juntas y en su orden, y al final lo ya visto por el agente y lo de carpetas de dependencias. Sin guardar la salida completa (no se omite nada). Si el orden no cambia, `None`.
- **Achicar** (`after::shrink`): el camino de siempre, sin ahorro mínimo; solo exige no pesar más que la original.
- **Salidas mixtas:** alcanza con el 60 % de líneas con forma y al menos 5. Las demás van tal cual, arriba; al achicar ocupan parte del tope y, si pasan de la mitad, no se interviene.
- **Paso de cada clave en el catálogo** (`Bound::step`, `Bound::fits_step`): lo usan la validación de `unicorn.toml` y el Manager. Reemplaza la regla suelta de `massive_factor` y la heurística de pasos del frontend.
- **Continuidad:** `replace` — se van `LARGE_FACTOR`, `MIN_SAVING` y la heurística de pasos del Manager. Compatibilidad: `not-applicable` (sin usuarios; un `unicorn.toml` con un valor fuera de paso falla al validar).

## Aceptación

- Tests de `config`: `after_budget` (reordenar hasta el disparador, tope normal y masivo arriba), paso de cada clave y de los valores por defecto, catálogo con `step`. **Verificado** (2026-12-09).
- Tests de `after.rs`: una salida chica solo se reordena (lo relacionado primero, dependencias al final, nada guardado); las líneas de un archivo quedan juntas y lo ya visto va al final; una salida mixta conserva sus otras líneas arriba (grande y chica); una salida mayormente de texto no se toca; una de ~1,7 × el tope se achica. **Verificado** (2026-12-09).
- Verificación completa: ver «Pasos».

## Pasos

Cambio chico, inline:

1. Config: `after_trigger`, `Output::after_budget`, `Bound::step` y validación por paso. Estado: **done**.
2. `run/after.rs`: reordenar bajo el disparador, achicar arriba, salidas mixtas. Estado: **done**.
3. Manager: `step` en `Setting`, texto de la clave nueva. Estado: **done**.
4. Docs (`hook.md`, `cli.md`, `instalador.md`) y verificación (`cargo fmt`, `clippy`, `cargo test`, `npm run check && npm run build`, `gofmt`, `go vet`, `go test`). Estado: **done**.

## Cierre (2026-12-09)

- Los 4 pasos hechos y verificados; la revisión estática de HEAD confirma que no quedan `LARGE_FACTOR`, `MIN_SAVING` ni la heurística de pasos del Manager.
- Docs: `hook.md`, `cli.md` e `instalador.md`.
- Lo que la revisión de calidad encontró (`after.rs` largo, recorrido de `Found` repetido, cabecera y tope en salidas mixtas, tests de borde) pasa a un spec nuevo.
- Archivo autorizado por el usuario el 2026-12-09 («archivemos esos 4, estuve probando esta todo OK (puedes marcar y archivar)»).
