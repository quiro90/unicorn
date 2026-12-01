# unicorn-lean-output

**Estado:** done (2026-12-01). Resultados de la prueba básica en [bench-dev/v0.1.3](../../docs/bench-dev/v0.1.3.md).

## Objetivo

Que Unicorn cueste menos que la búsqueda nativa, o lo mismo, sin perder precisión. Para eso:
- **salida corta y precisa por defecto**, para que el agente lea poco;
- **señales claras para cortar a tiempo**, para que no entre en loops de búsqueda;
- **resultados más relevantes**: que un resultado débil se diga débil y que el regex se comporte como el que ya usa la IA.

Origen: las corridas de desarrollo con v0.1.2 ([resumen](../../docs/bench-dev/v0.1.2.md), datos en [`bench/v0.1.2/`](../../../bench/v0.1.2/README.md)):
- **El acierto es el mismo** en las tres variantes.
- **Costo:** solo-Unicorn cuesta +45 % con Opus.
- **Tamaño de la salida:** unos 2.000 a 2.450 caracteres por llamada, contra unos 550 de grep. Hacen la misma cantidad de llamadas.
- **Loops en los modelos chicos:** Codex hace 7,5 llamadas por corrida, beam 11,5 y MiniMax 23.
- **La fuente web está rota** con GitHub y en sandbox de solo lectura.

Fuera de alcance:
- nuevas preguntas del kit donde grep sufra (van en `unicorn-final-eval` o en un cambio propio);
- índice de vectores (`unicorn-semantic-recall`);
- publicar resultados en los README;
- la medición general con varios modelos y agentes: la hace el usuario después, con la versión ya generada.

## Acuerdo (usuario, 2026-11-30)

- Diagnóstico del usuario: "grep nativo de IA devuelve poco por búsqueda… con unicorn devolvemos un ranking grande con demasiados detalles". Se acordó achicar los fragmentos "a lo más precisos", sin bajar a 1 o 2 resultados.
- Propuestas aceptadas (1 a 10 de la sesión):
  - salida corta;
  - cabecera mínima;
  - darle "más protagonismo" a `read`;
  - regla de parada;
  - `LIMIT` que indique qué hacer;
  - umbral de relevancia;
  - regex mejorado;
  - `def`/`refs`;
  - fuente web.
- **Strikes:**
  - **vacíos: 2 en total.** "1 empty se busca de otra forma, si hay resultados ok se sigue examinando, sino 2 empty chau… 2 en total, límite más claro";
  - **débiles:** "si se devuelve algo débil aclararlo que no es mejor match… regla de 3 o 4 strikes débiles puede detenerse".
- **Regex:** "debe ser lo más similar a lo que la IA suele usar para que sea natural usarla", como `rg`/`grep`.
- **Pruebas** (usuario, 2026-11-30): "pruebas básicas solo al final… mejoras y mediciones básicas mínimas con sonnet o opus (da igual)". La medición general de modelos va después y no forma parte de este spec.
- **Guía para el modelo:** se mejoran todas las superficies que lee el modelo, no solo la skill: la skill, las instrucciones del servidor MCP, las descripciones de las herramientas y un bloque opcional para `AGENTS.md`. Se mantiene el minimalismo.
- **Datos:** los de v0.1.2 y los de este cambio son de desarrollo. Van en `bench/v0.1.2/` (o en la versión que corresponda) y en `.litespec/docs/bench-dev/`, y no van a los README como resultado definitivo.

## Hallazgos (código actual)

- **Defaults** (`model.rs`):
  - `DEFAULT_MAX_CHARS = 6000`;
  - `AUTO_CONTENT = 3`: en `--detail auto`, los 3 primeros fragmentos llevan contenido y el resto va como ref;
  - `--max-fragments` 8 y `--max-files` 6, en `main.rs`.
  - Los fragmentos pueden tener 30 a 110 líneas: el de `arg.cpp` en q06 ocupaba 5.900 caracteres.
- **Cabecera:** `QUERY`, `STATUS`, `ROUTE`, `FILES/FRAGMENTS/CHARS/LIMIT/LOW`, `FILTER`, `COVERAGE` y `TRY` salen siempre que tienen datos. Son entre 5 y 7 líneas antes del primer resultado.
- **Confianza:**
  - `min_score` por defecto (`DEFAULT_MIN_SCORE`) oculta los débiles y solo cuenta `LOW: n`;
  - si todo queda por debajo, se entregan refs de respaldo (`context.rs:22`) sin decir que son débiles. Por eso apareció `package.nix` para "TPU".
- **Web:**
  - `sources/net.rs` respeta `robots.txt`, y por eso bloqueó `github.com/.../commits/master`;
  - la caché de fuentes usa la base del índice, y en el sandbox de Codex falló con "base de datos de solo lectura".
- **Skill:** `skills/unicorn/SKILL.md` tiene un tope de 25 líneas (`TestRepoSkillTemplate` del instalador), y el bench la inyecta en el prompt de las variantes mixed y unicorn. La línea de COVERAGE dice "`✗` … search it before concluding" y la de `empty` dice "→ `--regex`, `--stem`/`--prf`": las dos empujan a seguir buscando.

## Decisiones compartidas

- **Mismas reglas en CLI y MCP.** El MCP sigue armando el argv del CLI.
- **Libre de romper** la salida compact y los defaults, como en `unicorn-agent-controls`. Si cambia un campo existente del JSON, `schema_version` pasa a 6.
- **Medir sin agentes durante el cambio y con agentes solo al final.** Durante los pasos 01 a 05 se compara con el script de volumen del paso 00, que es local y no gasta cuota. Al final hay una única corrida mínima con Sonnet u Opus (paso 07). Nada se conserva si no baja el volumen de texto sin perder la evidencia visible.
- **Unicorn informa, la IA decide.** Las señales (`WEAK`, `NEXT`, conteo de vacíos) son objetivas, y la regla de parada vive en la skill.

## Continuidad

- `replace`:
  - el default de `search` (detalle y presupuesto);
  - la cabecera compact;
  - las líneas de COVERAGE y `empty` de la skill.
- `extend`:
  - señales de confianza;
  - opciones de regex;
  - operaciones `def`/`refs`;
  - errores de la fuente web.
- `preserve`:
  - `read` con ubicación;
  - filtros (`--include`/`--exclude`/`--kind`/`--must`/`--not`/`--near`);
  - `--detail fragments|full` para quien pida más;
  - memoria y `--offset`.

## Aceptación global

Medido con el kit sobre llama.cpp, con Claude Sonnet u Opus, en las variantes mixed y unicorn, 1 corrida, contra `bench/v0.1.2/`:
- **Texto:** el texto por llamada de Unicorn baja al menos un 50 % (hoy la mediana es de 1.987 caracteres).
- **Costo:** solo-Unicorn no cuesta más que native en código.
- **Acierto:** sin pérdida en las 14 preguntas de código.
- **Web:** la variante unicorn iguala a native en `w01`–`w03`, y en sandbox de solo lectura no falla por la base de datos.
- **Checks:** fmt, clippy (también `--no-default-features`), `cargo test --workspace`, y `go test` en `installer/` para la skill.

## Pasos

| Paso | Prerrequisitos | Estado |
|---|---|---|
| [00 Línea base y medición de volumen](00-linea-base.md) | none | done |
| [01 Salida corta por defecto](01-salida-corta.md) | 00 | done |
| [02 Señales de confianza y de límite](02-senales.md) | 01 | done |
| [03 Regex natural](03-regex.md) | 00 | done |
| [04 `def` y `refs`](04-def-refs.md) | 01 | done |
| [05 Fuente web](05-web.md) | 00 | done |
| [06 Guía para el modelo: skill, MCP y AGENTS.md](06-skill.md) | 01, 02, 03, 04 | done |
| [07 Pruebas básicas con un modelo](07-pruebas-basicas.md) | 05, 06 | done |

## Verificación global

- fmt, clippy (también `--no-default-features`), `cargo test --workspace` y `go test` en `installer/` en verde.
- Volumen: −58 % de caracteres por búsqueda sin perder evidencia.
- Acierto sin pérdida y la web de la variante unicorn funcionando con Sonnet.
- El costo **no se puede afirmar** con una corrida: este bench lo domina el contexto fijo. Queda para la medición general.
