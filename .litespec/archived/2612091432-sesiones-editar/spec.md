# Memoria de sesiones: editar el título del tema y las líneas de una nota desde el Manager

Estado del cambio: **done** (2026-12-09).

## Pedido y acuerdo (Explore confirmado, 2026-12-09)

Pedido: en Memorias › Sesiones, el popup de un tema solo deja ver y borrar. Gemma puede equivocarse, interpretar mal o poner un mal título, así que el usuario quiere corregirlo ahí mismo, de forma práctica.

Acordado con el usuario:

- Se edita **solo** el título del tema y el texto de las líneas vigentes de una nota. Fechas, agente, sesión, fuentes, tags, «Sin respaldo» y líneas reemplazadas (tachadas) no se editan. **No se agregan líneas.** Una línea que queda vacía se borra; una nota no puede quedar sin líneas.
- **Nota:** lápiz al lado de la «x» de borrar. En edición, las líneas se ven igual pero son campos; la «x» se oculta, el lápiz pasa a **Guardar** (✓) y aparece **Cancelar** (↶, sale sin guardar).
- **Título:** lápiz al lado del título en la cabecera del popup (o clic en el título); Enter guarda, Esc cancela.
- **Una edición a la vez:** mientras algo está en edición o tiene un cambio pendiente, los demás lápices y las «x» quedan desactivados. También mientras corre un procesamiento (`running`).
- **Guardado diferido:** al guardar, la vista muestra el texto nuevo y un aviso «Cambio guardado · **Deshacer**» durante **5 s**. Deshacer vuelve al texto anterior sin escribir nada. Al terminar los 5 s corre `unicorn memory sessions-edit`, que guarda y vuelve a calcular los vectores Blink. Si falla, la vista vuelve al texto anterior y avisa el error.
- **Que no se pierda:** el cambio pendiente vive en la app, no en el popup: cerrar el popup o cambiar de página no lo cancela. Al cerrar la app se guarda en el momento. Si otro aviso tapa el de Deshacer, el cambio igual se guarda a los 5 s.
- **Calidad pedida por el usuario:** estética igual a lo existente (nada que rompa la visual), SOLID, **sin duplicar código** y lógica organizada; cuidar la arquitectura. Ver «Arquitectura».

Autorizaciones: implementación autorizada el 2026-12-09 («si implementemos»), para los pasos 01–03. Archivo: no autorizado.

## Hallazgos verificados

- `topics::save` pone el título del tema solo al crearlo; `refresh_topic` actualiza tags, vector y fecha, nunca el título. Un título editado no lo pisa una corrida posterior.
- Cada línea guarda su vector (`lines.vector`); la nota, el de su texto entero (`pipeline::with_vectors`, que usa `extract::render`); el tema, el promedio de sus notas (`topics::centroid` dentro de `refresh_topic`). `recall` usa las líneas por significado y el título por palabras (`recall::by_relevance`); `add_lines` reemplaza por vector (`REPLACE`). Si cambia el texto y no el vector, la búsqueda sigue usando lo viejo: por eso hay que recalcular.
- `topics::view` devuelve `LineView { text, replaced }` sin id: para editar hacen falta los ids de las líneas.
- El borrado ya pasa por `unicorn memory sessions-forget` (`crates/unicorn-cli/src/memory.rs`), que se niega con una corrida en curso (`not_while_processing`) y escribe con `Store::write`. El CLI arma `embed` con `neural::embed(Model::Text, …)` para la corrida.
- Límites existentes: `MAX_TITLE` 200 y `MAX_LINE` 400 caracteres (`topics::clamp`).
- Manager: `SessionsForget`/`SessionsTopic` en `installer/sessions.go` llaman `memoryJSON`. El aviso es `app.say` (solo texto, 3,5 s; `App.svelte`, `.toast` en `app.css`). El cierre: Go frena Alt+F4 si `app.unsaved` (`SetUnsaved`) y la ventana llama `app.close()`. `Modal` recibe `title` como texto.

## Arquitectura

- **Núcleo dueño de las reglas.** Qué se puede editar, límites, línea vacía = borrar, nota sin líneas = error, ids que no son de esa nota = error y recálculo de vectores viven en `unicorn-core` (`memory/sessions/edit.rs`, nuevo). Go solo reenvía; el frontend solo evita lo obvio (Guardar desactivado si todo queda vacío). Sin validaciones duplicadas en Go.
- **Reusar, no copiar:** el recorte de textos sale de `topics::clamp` a una función compartida; los vectores de la nota usan `pipeline::with_vectors`; el promedio del tema sale de `refresh_topic` a una función que usan la corrida y la edición. Nada de una segunda versión de esas reglas.
- **Una responsabilidad por pieza en el frontend:** el guardado diferido con Deshacer es un módulo genérico de la app (`lib/pending.svelte.ts`, nuevo), que no sabe de sesiones; el aviso con botón es una extensión de `app.say`; el campo que «se ve igual pero se escribe» es un componente reutilizable; el popup del tema sale de `Sessions.svelte` a su propio componente.
- **Estética:** solo clases y variables existentes (`btn small`, `btn small danger`, `--line`, `--muted`, el `.toast` actual); los íconos nuevos siguen el trazo de `icons.ts`.

## Continuidad

- `extend`: `TopicView`/`LineView` (suman `id` de línea), `sessions-*` del CLI (suma `sessions-edit`), `ManagerService` (suma dos métodos), `app.say` (acción opcional), `Modal` (cabecera opcional).
- `preserve`: borrado de notas, temas y proyectos; `recall`; la corrida y su regla de reemplazo. Compatibilidad: `not-applicable` (sin usuarios; el JSON de `sessions-topic` cambia junto con su único consumidor, el Manager).

## Aceptación general

- En el Manager, editar el título de un tema o las líneas de una nota, esperar 5 s y volver a abrir el tema muestra el cambio; `unicorn recall` encuentra el texto nuevo, también por significado.
- Deshacer dentro de los 5 s deja la base igual que antes (no se escribe nada).
- Con un cambio pendiente o en edición no se puede abrir otra edición ni borrar.
- Cerrar la app durante los 5 s guarda el cambio.
- Verificación global: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `npm run check && npm run build`, `gofmt -l .`, `go vet ./...`, `go test ./...`. **Verificado** (2026-12-09): todo sin errores ni avisos (núcleo 566 tests).
- Prueba en la app (editar, Deshacer, bloqueo, cerrar durante los 5 s, tema claro y oscuro): **hecha por el usuario** (2026-12-09), sin fallas; no fue exhaustiva. Lo que cubren los tests es la lógica del núcleo y los argumentos de Go; el flujo de la vista no tiene test automático.

## Pasos

| Paso | Requiere | Estado |
|---|---|---|
| [01 Núcleo y CLI: `sessions-edit`](01-nucleo-cli.md) | — | done |
| [02 Manager Go: métodos y bindings](02-manager-go.md) | 01 | done |
| [03 Frontend: edición, guardado diferido y Deshacer](03-frontend.md) | 02 | done |

## Cierre (2026-12-09)

- Los tres pasos hechos; verificación global sin errores ni avisos; prueba en la app del usuario sin fallas.
- Desvío de diseño respecto de `03-frontend.md` › Piezas: quien agenda el guardado es `Sessions.correct` (`onsave(next, commit)`); `SessionsTopic` recibe `busy` y no llama a `pending`.
- Docs: `memoria.md` (Base, `sessions-edit`) e `instalador.md` (Memoria de sesiones).
- Lo que la revisión de calidad encontró (cierre con guardado fallido o en curso, título con `-`, `edited: false` ignorado, vectores sin Blink) pasa a un spec nuevo.
- Archivo autorizado por el usuario el 2026-12-09 («archivemos esos 4, estuve probando esta todo OK (puedes marcar y archivar)»).
