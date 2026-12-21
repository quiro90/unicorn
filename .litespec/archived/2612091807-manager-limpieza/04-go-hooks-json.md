# 04 Go: hooks y editor de JSON

Estado: done · Requiere: 03 (`hooks.go` y `fsutil.go`)

## Resultado

`hooks.go` y `json_edit.go` quedan sin campos ni funciones que no se usan, y sin bucles copiados. Los archivos de hooks que escribe cada cliente quedan byte a byte iguales que hoy.

## Hallazgos (base `fcba23f`)

- **`hookSpec.root`** (`hooks.go:36`) vale `hooksRoot` en los 7 clientes que tienen hook (`clients.go:66-93`), y Pi no lo usa. `hookTarget.root` (`hooks.go:84-87`) solo lo copia. Por ese campo:
  - `mergeHooks`, `removeHooks` y `containsHooks` reciben `root` aparte;
  - `append(append([]string{}, root...), event.name)` se repite 3 veces (`hooks.go:180`, `211` y `225`);
  - `removeHookEntries` pasa `spec.root` (312).
- **`ownHooksFile`** (`hooks.go:190-206`) arma el anidado a mano (bucle sobre `root`), igual que `nest()` (`json_edit.go:239`).
- **Código muerto:** `setPath` y `replaceValue` (`json_edit.go:254-278`) solo se llaman entre ellas. Ni el código ni los tests las usan.
- **Recorrido por claves repetido:** bajar por `keys` validando `{` intermedios y `[` final está 3 veces, en `upsertElement` (46-60), `removeElements` (~108-119) y `elementsAt` (156-167).
- **Inserción repetida:** «agregar un elemento al arreglo» (`upsertElement` 72-96: vacío o al final) repite la lógica de `insertIntoEmpty` e `insertMember` (280-310): sangría de la línea, `eolOf`, `layoutAt` y separador.

## Decisiones

- **Se quita `root`** de `hookSpec` y `hookTarget`. Todo usa `hooksRoot` directo, y una función `eventKeys(event) []string` arma la ruta. Si un cliente futuro necesita otra raíz, se vuelve a agregar ese día.
- **`hookTarget` sin `root`** se reduce a la ruta: `userHookFiles` devuelve `[]string`. Si así se lee peor, queda el struct con un solo campo.
- **`ownHooksFile`** usa `nest(hooksRoot, events)`.
- **`json_edit.go`:**
  - `walk(data, open, keys) (open int, found bool, err error)` nuevo, o el nombre que mejor lo diga, para el descenso común.
  - `upsertElement` necesita saber dónde se cortó (para insertar el resto anidado), así que `walk` devuelve también el índice de la clave que faltó.
  - `appendToContainer(data, open, closeIdx, rendered)` nuevo, o el nombre que mejor lo diga: lo comparten el arreglo y el objeto.
  - *Si unificar la inserción obliga a ramas por tipo de contenedor que se leen peor que hoy, se unifica solo el recorrido y se anota.*
- Se borran `setPath` y `replaceValue`.

## Tareas

- [x] **`hooks.go` y `clients.go`:** quitar `root`, agregar `eventKeys`. Simplificar `userHookFiles`, `mergeHooks`, `removeHooks`, `containsHooks`, `ownHooksFile` y `removeHookEntries`, y sus llamadas en `installHooks` y `pi.go`, si corresponde.
- [x] **`json_edit.go`:** borrar el código muerto, agregar `walk` y la inserción común. `upsertElement`, `removeElements` y `elementsAt` usan `walk`.
- [x] **Tests:** ajustar los de `hooks_test.go` que pasen `root`.

## Aceptación

- Requerido: `go vet ./...` y `go test ./...` ok. `hooks_test.go` cubre la fusión, la eliminación, los archivos propios, la forma inesperada y el respaldo.
- Requerido: `grep -n "root" hooks.go clients.go` solo en `hooksRoot`. `grep -n "setPath\|replaceValue" *.go` sin resultados.
- **Test de regresión nuevo, si no existe:** `mergeHooks` sobre un JSON con CRLF y sangría de tab, con un arreglo vacío y con uno que tiene elementos. La salida es igual a la de hoy (snapshot tomado antes de cambiar `json_edit.go`).

## Resultado de checks

- `gofmt -l .` vacío, `go vet ./...` ok, `go test ./...` ok (2026-12-09).
- **Snapshot antes y después.** Un test temporal guardó la salida de `mergeHooks` y `removeHooks` para Claude Code, Qoder y Copilot (archivo propio) sobre 5 entradas: CRLF con tab y arreglo vacío, CRLF con elementos, sin `hooks`, `{}` y compacto. La comparé byte a byte después del cambio y es idéntica. Después borré el test temporal.
- **Test permanente nuevo:** `TestHooksKeepCRLFAndTabs` (`hooks_test.go`), con la salida exacta para el arreglo vacío y para uno con elementos.
- `grep root hooks.go clients.go` sin resultados.
- `setPath` y `replaceValue` borradas.
- Diff: `hooks.go`, `json_edit.go` y `clients.go`, +117/−196 líneas.

**Decisiones:**
- `hooksRoot` (slice) pasa a `const hooksKey = "hooks"` y `eventKeys(event)`. `userHookFiles` devuelve `[]string`, porque `hookTarget` solo copiaba `root`. El helper de test `hookPaths` era idéntico a `userHookFiles` y se borró.
- `ownHooksFile` arma `{version, hooks}` directo con `hooksKey`; `nest` no hace falta con una sola clave.
- `descend(data, open, keys)` es el recorrido común. Devuelve dónde abre cada clave encontrada y corta en la que falta. Lo usan `upsertElement`, `removeElements` y `elementsAt`.
- La inserción se unificó: `appendChild(data, open, closeIdx, children, render)` agrega al final de un objeto o un arreglo con el estilo de sus hijos. Reemplaza `insertIntoEmpty`, el viejo `insertMember` y la rama de agregar de `upsertElement`. Quedó más corto y sin ramas por tipo.
- La condición de «vacío en varias líneas» del arreglo ahora es la misma que la del objeto (`|| open == skipSpace(data, 0)`). Para un arreglo es equivalente, porque nunca es el valor raíz (`topObject`).

Docs: hook. Los hooks de los clientes con JSON viven bajo `hooks.<evento>` (`hooksKey` y `eventKeys` en `hooks.go`). `json_edit.go` edita conservando el estilo del archivo (CRLF, sangría y una o varias líneas) con `descend` y `appendChild`.
