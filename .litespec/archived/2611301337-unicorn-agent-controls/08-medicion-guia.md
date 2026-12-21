# 08 Medición y guía (primera ronda)

**Estado:** done (2026-11-30). Decisiones cerradas con el usuario (abajo). La guía final y la medición final pasan a [14](14-guia.md) y [15](15-medicion-final.md).

**Resultado:** se sabe qué controles sirven a un agente real y la skill/MCP enseñan solo esos, sin pasar de 25 líneas.

- A (sin agentes): consolidar en `unicorn-bench-dev/results/` las mediciones de los pasos 01–07 contra la línea base del paso 00; al final, una sola corrida de las reservadas.
- Guía: una línea en `skills/unicorn/SKILL.md` y en `SEARCH_GUIDE` (`mcp.rs`) con los flags conservados, del estilo "Narrow: `--exclude dir/,*.md` · `--only code` · `--kind const` · `--must T` · `--near file:line` (what you are reading)" y, si se conserva, la búsqueda por nombre del paso 07. Compactar otras líneas para seguir en ≤25.
- B (con OK del usuario sobre el número de corridas): Sonnet, 9 dev, skill base frente a skill final, protocolo del paso 00. Resultados en `unicorn-bench-dev/results/B.csv`. Privados: no van a `BENCHMARKS.md`.

## Tareas

- [x] Filas de A por flag; decisión registrada (conservado o descartado y por qué) en cada paso.
- [x] Skill, `SEARCH_GUIDE`, README EN/ES con los conservados; `TestRepoSkillTemplate` en verde.
- [x] B si el usuario lo autoriza; conclusiones en `unicorn-bench-dev/notas.md` (no publicables).
- [x] `.litespec/docs/cli.md` y `busqueda.md` con los controles de 01–07. El contrato final se actualiza en 09–14; `index.md` marca el cambio como hecho al archivar.

## Aceptación

- Ningún flag en la skill sin una medición que lo respalde; los flags sin mejora se resolvieron con el usuario. Checks globales en verde.

## Hecho

- Consolidado en `Desarrollo/unicorn-bench-dev/notas.md` (privado) y `results/` (A-controles por paso, A-rutas, A-tiempo, A-archivos, B-base/B-final).
- Skill (`skills/unicorn/SKILL.md`): línea `unicorn search --files "*name*"`; línea "Steer the next search" con `--exclude dir/,*.md` (y `./dir`, absolutas), `--kind const`, `--must Name`, `--prefer dir/` (acotado), `--near file:line`; `STATUS: partial`. Se fusionaron `Line`+`FAMILY` y `LIMIT`+"ver más" para seguir en ≤25 líneas. `SEARCH_GUIDE` (`mcp.rs`) con lo mismo en forma de parámetros. `--only` y `--not` no figuran: no hay medición que los respalde.
- Reservadas (q06, q08, q12, q13) con el binario final: A-base idéntica a la base (sin flags no cambia nada).
- B final (Sonnet, 1 corrida, 9 dev): 9/9 como la base; llamadas a Unicorn 31 → 27, usos de herramienta 42 → 38, tokens iguales (~560k). El tiempo (250 → 400 s) no es comparable: q01, con las mismas herramientas, pasó de 17 a 34 s. Los agentes casi no usaron los flags nuevos (`--kind const` 1 vez).

## Verificación

- `go vet` y `go test -count=1 ./...` en `installer/` (incluye `TestRepoSkillTemplate`) en verde. fmt, clippy (también `--no-default-features`) y `cargo test --workspace` en verde con el binario final.

## Decisiones (usuario, 2026-11-30)

1. **`--only`: se saca** (paso 09). "Tipos preseteados sin que la IA sepa todo lo que abarcan traen más dudas que solución; mejor dejarle definir y ser claro." Lo reemplaza `--include` con la sintaxis de `.gitignore`, combinable con `--exclude`.
2. **`--not`: se conserva**, junto a `--must`. "Es distinto a `--exclude`: saca contenido; `--exclude` saca archivos." No es `--offset` (paginación). El caso de q05 no lo probó bien: la palabra elegida no estaba en los fragmentos que molestaban.
3. **`--prefer`: se conserva**, último en su grupo, con la guía "un directorio acotado". Solo sirve si la IA ya sabe dónde está lo útil.
4. **`--path`: se conserva.** Dice desde dónde se busca (también fuera del proyecto o varias raíces); `--include` filtra dentro de esa raíz.
5. **Sugerencias en la salida (`TRY: --exclude …`):** idea anotada para un spec propio (`.litespec/docs/index.md`); requiere definir reglas objetivas.

Docs: cli — `--only` se saca en 09; `--not` y `--prefer` se conservan con guía; los datos de esta ronda son privados (`unicorn-bench-dev/notas.md`).
