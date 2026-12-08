# Correr el benchmark de un tirón

## Lo más simple: una terminal, sin agente coordinador

Así se hicieron las pruebas del kit. Desde la raíz del repo, con `unicorn` 0.1.2 en el PATH y el CLI del agente con sesión iniciada:

```sh
python bench/archive/fetch.py                                    # una sola vez: corpus (~195 MB)
python bench/archive/run.py --agent claude --model sonnet        # todo: 17 preguntas x 3 variantes x 3 corridas
```

`run.py` corre las tres variantes, califica y deja el informe al lado del CSV (`bench/results/<fecha>-<agente>-<modelo>-<máquina>.md`). No pregunta nada:
- si se corta (cerraste la terminal, se cayó la red), lanzá el mismo comando y sigue desde donde quedó;
- si una corrida vuelve sin respuesta o sin métricas (tokens, costo), la repite hasta 3 veces;
- si fallan 3 preguntas seguidas aun con los reintentos (sesión vencida, cuota agotada), corta y dice dónde mirar;
- lo que el corrector no puede decidir queda en `review`. Se revisa después, cuando quieras: `python bench/archive/grade.py <csv> --review`.

Otros agentes: `--agent codex`, `--agent opencode --bin <ruta del CLI>`. `python bench/archive/run.py --list-agents` muestra cuáles responden. Para algo corto: `--runs 1` o `--question q01,q05`.

Tabla central con todos los CSV:

```sh
python bench/archive/report.py "bench/results/2*.csv" --csv bench/results/summary.csv > bench/results/summary.md
```

## Con un agente que lo lance por vos

Si preferís que lo haga el agente, abrilo en la raíz del repo y pegale el bloque de abajo. Para que no se frene a pedir permiso en cada comando, dale permiso para `python bench/archive/*` (en Claude Code: "Allow always" la primera vez o un modo de permisos automático). El agente no responde las preguntas: lanza su propio CLI en procesos aparte, así su contexto no entra en los números.

```text
Corré el benchmark de bench/ de punta a punta, sin preguntarme nada. Pegar este mensaje es
mi autorización para todo lo que sigue, incluida la descarga del corpus. No edites
questions.json, agents.json, los prompts ni el corpus. No hagas commit.

1. Identificate (agente y modelo exacto) y buscá tu entrada en bench/agents.json
   (claude, codex, opencode). Si tu CLI no está en el PATH, buscá su ejecutable y pasalo
   con --bin. Si no hay entrada para vos, copiá "generic" con tu nombre y ajustá "bin"
   y "run" para que tu CLI reciba el prompt y responda sin intervención.
2. Si `python bench/archive/fetch.py --check` falla, corré `python bench/archive/fetch.py`.
3. Lanzá EN SEGUNDO PLANO (tarda horas; no lo corras en primer plano porque tu terminal
   tiene límite de tiempo):
   python bench/archive/run.py --agent <vos> --model <tu modelo> --runs 3
   Revisá el progreso cada tanto. Si termina con "CORTE", leé el stderr.txt que indica,
   arreglá lo que sea del entorno (no del kit) y relanzá el mismo comando: sigue desde
   donde quedó. Si no se puede arreglar sin mí, recién ahí pará y decime por qué.
4. Al terminar, leé el informe .md que quedó al lado del CSV y regenerá la tabla central:
   python bench/archive/report.py "bench/results/2*.csv" --csv bench/results/summary.csv > bench/results/summary.md
5. Resumime en pocas líneas qué cambia en mixed y unicorn frente a native (correctas,
   tokens, costo, tiempo y llamadas), incluidos los casos donde Unicorn no gana, y
   cuántas filas quedaron en review.
```

## Agentes sin CLI (apps de escritorio)

Estos agentes no pueden lanzarse a sí mismos. Se usa el modo manual de `bench/README.md`:

1. Pegá cada prompt de `bench/prompts/<variante>/<id>.md` en una sesión nueva.
2. Guardá la respuesta en un archivo.
3. Registrala con:

```sh
python bench/archive/record.py --agent minimax --model <modelo> --question q01 --variant native \
  --answer respuesta.md --duration 42 [--tokens-in N --tokens-out N --cost X --tool-calls N]
```

`record.py` copia la respuesta a `bench/work/` y suma la fila al mismo CSV, con los datos del entorno completos. Lo que la app no muestre se deja sin pasar: queda vacío, no se estima.
