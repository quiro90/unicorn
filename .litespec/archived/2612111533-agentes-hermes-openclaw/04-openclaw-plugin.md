# 04 — OpenClaw: plugin, activación y aviso

Depende de los pasos 00, 01 y 02, y de D3 y D4.

## Archivo propio con marca: un solo mecanismo para Pi y OpenClaw

- Hoy `tsExtension` y `pi.go` escriben **un** archivo con plantilla embebida, ruta del binario y marca en la primera línea. El plugin de OpenClaw necesita lo mismo, pero en una **carpeta** con dos archivos.
- Se generaliza en lugar de copiar:
  - `tsExtension` pasa a ser una clase «archivos propios con marca» (por ejemplo `ownScript`).
  - Cada fila declara su plantilla (`//go:embed`), su marca y sus archivos.
  - Escribir, reconocer y borrar pasan por el mismo código.
  - `pi.go` queda solo con lo que es de Pi, o desaparece si no le queda nada propio.
- Se limpian los comentarios y nombres que hablen solo de Pi (AGENTS.md, Limpieza).
- Los tests de Pi (`TestPiExtensionFollowsTheSelection`) tienen que seguir pasando sin cambiar su intención.

## El plugin

- `installer/openclaw_plugin/openclaw.plugin.json` (manifiesto mínimo del paso 00) e `installer/openclaw_plugin/index.ts`, embebidos.
- La primera línea de `index.ts` es la marca. `__UNICORN_BIN__` se reemplaza por la ruta del binario en JSON, como en Pi.
- **Fino:** no reescribe ni decide. Arma el evento al estilo Claude Code con los nombres de OpenClaw (`tool_name`, `tool_input`, `cwd`, `session_id` y `host` si existe), llama a `unicorn hook <evento> --agent openclaw` por stdin con `spawn` y sin shell, y aplica la respuesta:
  - `updatedInput` → `{ params }`.
  - `permissionDecision: "deny"` → `{ block: true, blockReason }`.
  - `additionalContext` → `appendSystemContext`, pedido una vez por sesión y repetido igual.
- **Falla abierta:** error, salida vacía, JSON inválido o más de 5 s devuelven `undefined` (sin decisión). Usa la señal de aborto si el evento la trae.
- Comentarios del archivo en español (por qué); textos que ve el modelo, en inglés.

## Activación (D3)

- Opción (a): no hace nada más.
- Opción (b): corre `openclaw plugins enable unicorn`, con `--profile <n>` para los perfiles que no son el principal. Lo corre una función inyectable (`runOpenClaw`), para que los tests no ejecuten nada real. El resultado se trata como texto.
- Opción (c): si `openclaw` no está, un `NextStep` con el comando exacto.
- Desinstalar borra la carpeta. Si en (b) se activó, corre `plugins disable unicorn`, o lo informa si `openclaw` no está, para no dejar una entrada que apunte a nada.

## Aviso

`note`: «OpenClaw: reinicia el gateway (`openclaw gateway restart`) para cargar el plugin.» / en inglés.

## Tests (home temporal, runner de `openclaw` falso)

- Instalar escribe los dos archivos con la ruta del binario; reinstalar no duplica.
- Desmarcar el perfil borra la carpeta.
- Una carpeta `unicorn/` sin marca no se toca.
- Con (b): se llama al runner con los argumentos esperados por perfil; si falla, aparece el `NextStep`.
- Pi sigue igual.

Estado: done.
