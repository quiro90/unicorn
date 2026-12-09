# 02 Manager Go: métodos de edición y bindings

## Resultado

La ventana puede pedir los dos cambios del paso 01 con métodos tipados del `ManagerService`, y ve el id de cada línea.

## Requiere (paso 01)

`unicorn memory sessions-edit --topic <id> --title <t>` y `--note <id> --lines '<json [{id,text}]>'` → `{"edited": bool}`; error si hay corrida o el cambio no es válido. `sessions-topic` trae `id` por línea.

## Decisiones locales

- En `installer/sessions.go`, al lado de `SessionsForget`: `SessionsRenameTopic(topic int64, title string) error` y `SessionsEditNote(note int64, lines []SessionsLineEdit) error`. Cada uno arma sus argumentos y llama `memoryJSON`; el JSON de líneas con `json.Marshal`. Sin validar en Go: las reglas son del núcleo (sin duplicarlas).
- `SessionsLine` suma `ID int64 \`json:"id"\``; `SessionsLineEdit` (nuevo) `{ID int64 \`json:"id"\`; Text string \`json:"text"\`}`.
- Bindings TS versionados: `wails3 generate bindings -d frontend/bindings -ts -i` (desde `installer/`).

## Tareas

- [x] Tipos y métodos en `sessions.go`.
- [x] Test con el `memoryRunner` falso (como los de `SessionsForget`): los argumentos exactos de cada método, el JSON de líneas y que un error del binario se devuelve.
- [x] Bindings regenerados.
- [x] Docs: tabla de `instalador.md` (`Sessions*`) si nombra métodos; si no, `Docs: none` para este paso.

## Aceptación

- `go test ./...` con el test nuevo; `gofmt -l .` vacío; `go vet ./...`.
- Los bindings tienen `SessionsRenameTopic`, `SessionsEditNote`, `SessionsLineEdit` y `SessionsLine.id`; `npm run check` pasa.

## Resultados

- `SessionsRenameTopic`, `SessionsEditNote`, `SessionsLineEdit` y `SessionsLine.ID` en `sessions.go`. Tests en `memory_test.go`: `TestSessionsEditsReachTheBinaryWithTheirArguments` y `TestSessionsEditErrorsFromTheBinaryReachTheWindow`. Bindings regenerados (`managerservice.ts`, `models.ts`, `index.ts`).
- `gofmt -l .` vacío, `go vet` y `go test ./...` ok.

Docs: instalador.md › Memoria de sesiones — la ventana corrige con `SessionsRenameTopic` y `SessionsEditNote`; Go no valida, solo reenvía a `sessions-edit`.
