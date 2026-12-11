# 03 — Hermes: skill, hook en YAML y aviso

Depende de D2 (dependencia YAML aprobada y bajada con permiso) y de los pasos 00, 01 y 02.

## Clase de archivo `mergedYAML`

- `hookFile` suma `mergedYAML`: los hooks de Unicorn se fusionan en el `config.yaml` del perfil y todo lo demás queda igual, como `mergedJSON`.
- Un archivo nuevo `installer/yaml.go` tiene solo la edición del YAML, con la API de nodos de `go.yaml.in/yaml/v3`:
  - `upsertYAMLHooks(data, binPath, spec)` crea `hooks:` si falta. Por cada evento, quita las entradas de Unicorn y agrega la nueva. No toca las otras entradas, el orden ni los comentarios.
  - `stripYAMLHooks(data, spec)` quita las entradas de Unicorn, borra el evento si quedó vacío y `hooks:` si quedó vacío.
  - Una entrada es de Unicorn si su `command` contiene `hook <evento> --agent hermes`. Es el mismo criterio que `containsHooks` en JSON.
- `mergeHooks`, `removeHooks` y `containsHooks` despachan por `spec.file`, como ya hacen con `tsExtension`. `registry.go`, `detect` y `pruneDeselected` no tienen un caso aparte.
- Un `config.yaml` que no se puede leer da `errUnmergeable` con un mensaje claro y **no se pisa**. `manualHint` lo informa, como hoy con un JSON roto.

## Comando del hook

- `hookCommand` con la regla de Hermes: la ruta con `/`, porque `shlex.split` en modo POSIX toma `\` como escape. Lleva comillas si tiene espacios. Es un campo de `hookSpec` (por ejemplo `shlexCommand bool`) y no un caso suelto.
- `timeout: 10` en cada entrada. Ni `fail_closed` ni `hooks_auto_accept`.

## Eventos de la fila

`preTool("pre_tool_call", "terminal|search_files|web_search|web_extract")`, el post-tool elegido en el paso 00, y `hookEvent{name: "pre_llm_call", arg: "session-start"}`.

## Aviso (D1)

- `note`: «Hermes: aprueba el hook la primera vez que abras `hermes chat` (en el gateway o cron queda inactivo hasta aprobarlo).» / en inglés.
- El Manager **no** escribe `shell-hooks-allowlist.json`.

## Tests (home temporal, sin Hermes real)

- Instalar en un `config.yaml` con comentarios y otras claves conserva todo.
- Reinstalar no duplica.
- Desmarcar el perfil quita solo lo de Unicorn.
- Un `config.yaml` inválido no se pisa.
- Un hook de la persona en el mismo evento queda intacto.
- La skill se copia en cada perfil elegido y se quita al desmarcarlo.
- La vista previa de desinstalar lista el hook y la skill de Hermes.

Estado: done.
