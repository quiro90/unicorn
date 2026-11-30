# 00 Conjunto de pruebas fijo y línea base

**Estado:** done (2026-11-30).

**Resultado:** antes de tocar código existe un conjunto de pruebas fijo, reproducible y privado, con su línea base medida. Cada paso posterior se compara contra esta línea con las mismas preguntas, el mismo corpus y el mismo protocolo.

Por qué (usuario, 2026-11-30): no está claro qué tan fiables son los escenarios actuales. El corpus de `unicorn-context-eval` vive en un scratchpad temporal de otra sesión (`root` en `bench/context-eval.local.json`), y los términos de "segunda vuelta" de los pasos 02–06 no estaban fijados.

## Qué se fija

- **Ubicación:** `C:/Users/Juan Quiroga/Desarrollo/unicorn-bench-dev/` (abajo `<D>`), **fuera del repo**: el recorrido de Unicorn lee el `.gitignore` de los directorios padre, y el del repo ignora `*.exe` y lo ignorado por git, lo que arruinaría las búsquedas sobre el corpus. Por eso no se usa `bench/dev.local/` ni se toca `.gitignore`.
- **Corpus:** `<D>/corpus/`, copia del snapshot de `unicorn-context-eval` (pixan_art 5691612 + cambios locales; 1035 archivos, 13 459 062 bytes, idéntica). Inmutable.
- **Preguntas** (nuevo): `<D>/queries.json`, una copia de `context-eval.local.json` con `root` apuntando al corpus nuevo y un campo `controls` por pregunta (ver abajo). Las decisivas no cambian salvo un error comprobado, y en ese caso se anota.
- **Entorno:** binario release; `UNICORN_HOME` limpio (motor `none`, sin fuentes externas); índice fijo en `<D>/idx/<variante>/`, construido una vez por binario. Se anota el commit de cada binario.
- **Referencia:** el binario de `14acdd7` (línea base) se guarda como `<D>/bin/unicorn-base.exe`, así "antes" se puede volver a correr en cualquier momento.

## Escenarios

1. **A-base:** 9 preguntas dev × 3 estilos (natural, code, regex) con `visible.py run`. Mide estado, tokens, decisivas visibles/cut/ref/absent.
2. **A-controles:** casos de segunda vuelta por flag, fijados en `controls` **antes** de implementar, a partir de la salida de A-base:
   - `only`: q04, q05, q07 → `--only code` frente a `--exclude "*.md"` y frente a ningún filtro;
   - `kind`: q03, q05, q09 → `--kind const`;
   - `must`/`not`: q02 (`--must isBusy`), q03, q04, q09 → un término tomado de la primera salida;
   - `prefer`: las preguntas en las que A-base deja la decisiva como `ref` o `cut` y el directorio correcto aparece en la salida;
   - `near`: q02 y q04 → `--near` en el archivo:línea de la primera decisiva visible.
   En la línea base estos casos se corren sin el flag (el binario base no lo tiene); el "después" agrega el flag.
3. **A-rutas** (pass/fail): `"stamp floats" --exclude X` con X = `.litespec/archived`, `./.litespec/archived`, la ruta absoluta y `.litespec\archived`; `--exclude nada/`. En la base se espera que fallen `./` y la absoluta (hallazgo del spec).
4. **A-tiempo:** mediana de 5 corridas de una búsqueda con `--exclude` de un directorio grande del corpus, con índice y sin índice.
5. **B (Sonnet, opcional por corrida):** las 9 preguntas dev con el protocolo de `bench/prompt-contexto.md`, cambiando el modelo a Sonnet: skill actual (base) frente a la skill final del paso 08. 1 corrida por pregunta (usuario, 2026-11-30). Se registran calificación, llamadas, tokens y costo estimado, como en `contexto-B.csv`.
6. **A-archivos** (para el paso 07), fijadas en `files_queries`: a1 ejecutable de consola de 7-Zip (`C:/Program Files/7-Zip` → `7z.exe`), a2 ejecutable de Git Bash (`C:/Program Files/Git`, 9571 archivos → `git-bash.exe`), a3 credential helper de Git a nivel sistema (`etc/gitconfig:17`, contenido).
7. **Reservadas** (q06, q08, q12, q13): solo A-base ahora y una vez al final (paso 08). No se usan para ajustar flags ni constantes.

## Registro

- Todo va a `<D>/results/` (`<escenario>-<variante>.csv`, `B-<variante>.tsv`) y a `<D>/notas.md`. Un solo script corre A-controles, A-rutas, A-tiempo y A-archivos con cualquier binario: `python -I -X utf8 <D>/scripts/run_all.py <variante> [--flags]`. A-base: `bench/visible.py run <D>/bin/unicorn-<variante>.exe <D>/queries.json --set all --style all --csv …` (sin `-- --fresh`: el script ya lo pasa). B: `<D>/prompts/<q>-<variante>-b1.txt`, envoltorio `<D>/bin/u.sh`; el agente lee su prompt de ese archivo (1 uso de herramienta más, igual en todas las corridas).
- Etiqueta: "desarrollo, no publicable". No va a `bench/BENCHMARKS.md`, `bench/results/`, los README ni `.litespec/docs/benchmarks.md`. Publicarlo o no se decide después, aparte.

## Tareas

- [x] Copiar el corpus, `.gitignore`, `queries.json` con `root` nuevo; binario base guardado.
- [x] Índice fijo y comprobación de que A-base con el corpus nuevo da lo mismo que `contexto-A.csv` (filas `base`) o que las diferencias quedan explicadas.
- [x] Fijar `controls` por pregunta desde la salida de A-base.
- [x] Correr A-base, A-controles (sin flag), A-rutas y A-tiempo con el binario base.
- [x] B base con Sonnet, si el usuario aprueba el número de corridas.

## Aceptación

- Correr dos veces A-base con el mismo binario da CSV idénticos (salvo tiempos).
- `queries.json` tiene `controls` en todas las preguntas que nombra la sección de escenarios, fijados antes del primer cambio de código del paso 01.
- A-rutas reproduce el hallazgo: `./` y la ruta absoluta no excluyen en la base.

## Resultados (binario base `14acdd7`, 2026-11-30)

- Corpus validado: los binarios viejos de `unicorn-context-eval` (`base`, `try`) dan sobre la copia exactamente las filas de `contexto-A.csv`, y `14acdd7` da lo mismo que `try`. A-base corrido dos veces: CSV idénticos.
- A-base (13 preguntas × 3 estilos): decisivas visibles natural 2/19, code 5/19, regex 13/19; ~1179/944/762 tokens de media. Las consultas naturales quedan dominadas por docs (incluidas `.litespec/archived/`).
- A-rutas: `.litespec/archived` excluye (0 fragmentos ahí); `./.litespec/archived`, la ruta absoluta y `.litespecrchived` no excluyen nada (2 fragmentos) y no avisan; `nada/` no avisa. Hallazgo ampliado: la barra invertida también falla.
- A-tiempo (mediana de 5): corpus con índice 203 ms, `--exclude .litespec/` 149 ms, sin índice 507 ms; Git (sin índice) 1035 ms, con `--exclude usr/,mingw64/share/` 988 ms (la coma todavía no es lista: hoy ese exclude no coincide).
- A-archivos: el contenido no encuentra `7z.exe` ni `git-bash.exe` (los binarios se saltean); a3 deja `etc/gitconfig:17` absent.
- B base (Sonnet, 1 corrida, skill actual): 9/9 correctas; 31 llamadas a Unicorn, 3 Read, 42 usos de herramienta, 559 670 tokens, 249,7 s en total. Detalle en `<D>/results/B-base.tsv`.

Docs: none (datos de desarrollo, privados).
