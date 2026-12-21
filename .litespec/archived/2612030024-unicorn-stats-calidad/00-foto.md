# 00 Foto de la salida actual

**Estado:** done (2026-12-03).

**Resultado:** hay con qué comparar para afirmar "misma ventana, mismos textos".

## Tareas

- [x] Con un `Project` fijo (el `sample_project` de los tests, más uno con `index_runs = 1` y caché sin uso, y una lista de 2 proyectos para `--all`), volcar a un archivo fuera del repo (scratchpad) la salida de `layout` en es y en en, para anchos 20/60/80/120 y `Term::plain()`, con los 3 cuadros (`Still`, `Breath`, `Blink`) y una frase fija. Con escapes incluidos (la foto cubre también los colores).
- [x] Volcar también `stats.json` después de una secuencia fija de `stats::apply` (consultas parecidas, distintas, con y sin huella) y `Stats::total()`.
- [x] El volcado es un test temporal (`#[ignore]` o un `eprintln!` local) que **no** queda en el repo; lo que sí queda es el test de texto exacto del paso 05.

## Aceptación

- Al final de los pasos 01–03 la foto se regenera y es idéntica (`fc /b` o `cmp`).

## Hecho

- Volcado temporal (test `#[ignore]`, borrado al final) a la carpeta de trabajo de la sesión: `layout` en es/en para 3 proyectos (completo, con caché sin uso e índice en singular, y `--all` con lista), 2 frases, `Term::plain()`, anchos 20/60/80/120 y sin 24 bits, con los 3 cuadros: 216 vistas, ~1,3 MB con escapes. Y `stats.json` + `total()` después de cada uno de 9 `apply` (parecidas, distintas, sin huella, otro proyecto, fuera de tiempo).
- Comparado con `cmp` después de los pasos 01–02, 03 y al final: idéntico.
