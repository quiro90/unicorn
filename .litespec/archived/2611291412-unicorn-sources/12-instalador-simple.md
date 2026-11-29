# 12 · Instalador simplificado

Execution: medium | review: la key de Brave solo va al almacén del SO, nunca a archivos, logs ni pantalla

**Prerrequisitos:** 08 (instalador con fuentes) y 11 (formato de `[keys]` y de la entrada del keyring).

**Resultado:** el instalador hace solo dos preguntas (otros MCP y Brave). Todo lo que funciona sin configurar queda activo, y al final se muestra un resumen claro de las fuentes.

## Decisiones (reemplazan partes del paso 08)
- Las fuentes web gratuitas quedan **siempre activas**. Se eliminan el multiselect de fuentes web y el flag `--web <lista>`. `sources.toml` no escribe `web` (en Rust, `None` = todas las preseteadas).
- `--mcp-sources <lista|all|none>` pasa a ser `--other-mcp yes|no` (por defecto `no`). En el asistente es un sí/no: "¿Usar tus otros MCP como fuentes de búsqueda? Se intenta con los configurados en tus clientes; los que no funcionen se ignoran."
  - sí → `sources.toml` sin la clave `mcp`, y Rust ofrece todos los stdio descubiertos;
  - no → `[mcp]` vacío.
  - Se elimina el multiselect de servidores; la detección queda solo para el resumen.
- `--brave` / pregunta "¿Activar Brave Search? Requiere API key (tarjeta; USD 5/mes de crédito ≈ 1 000 búsquedas)":
  - si la respuesta es sí, pide la key con entrada oculta (huh `EchoMode(Password)`; en modo plain, lectura sin eco) o la toma de la variable `UNICORN_KEY_BRAVE` con `--yes`;
  - la guarda con `zalando/go-keyring` en la misma entrada que lee Rust (formato del paso 11);
  - escribe `[keys] brave = "UNICORN_KEY_BRAVE"` con el comentario de propósito.
  - Si el almacén no está disponible, avisa: "definí la variable de entorno UNICORN_KEY_BRAVE" y no escribe la key en ningún lado.
- El registro (`installations.json`) anota el **id** de la key (nunca el valor). La desinstalación borra la entrada del almacén.
- Resumen final, por ejemplo: `Fuentes: web (wikipedia, stackoverflow, …, ddg) · Brave ✓ · otros MCP: se intentará con jira, github`. Con "no", `otros MCP: desactivado`.
- Skill:
  - la línea de MCP queda sin nombres: "MCP sources (`--mcp x`): `unicorn sources` lists them." `<!-- sources: mcp -->`;
  - la línea de web lista las gratuitas más `brave` solo si se activó;
  - se quitan los placeholders que ya no hacen falta.

## Tareas
- [ ] Opciones, plan, asistente y flags (`--other-mcp`, `--brave`), quitando lo que reemplazan.
- [ ] `keys.go` con go-keyring (Set/Delete). En los tests, un keyring en memoria (`keyring.MockInit()`); nunca el real.
- [ ] `writeSources` reescrito: sin `web`; `mcp` ausente o vacío; `[keys]`.
- [ ] El resumen final, la skill y la desinstalación (borrar la key).
- [ ] Tests:
  - `--yes` → skill sin MCP, `[mcp]` vacío, sin Brave;
  - `--other-mcp yes` → sin clave `mcp`;
  - `--brave` con la variable → la key en el mock, `[keys]` escrito, y el valor ausente de `sources.toml`, de `installations.json` y del log;
  - la desinstalación borra la key del mock;
  - `TestRepoSkillTemplate` con ≤25 líneas en todas las combinaciones.

**Hecho (2026-11-29).** Executed: executor; corrections: 0.
- Evidencia: `go vet ./...` y `go test ./...` en verde. Tests:
  - `TestBraveKeyOnlyGoesToTheStore`: el valor no aparece en ningún archivo ni en la salida, y la desinstalación lo borra;
  - `TestYesInstallsWithoutOtherMCPNorBrave`, `TestOtherMCPYesOmitsMCPKey`, `TestMissingStoreWarnsAndWritesNoKey`, `TestBraveWizardAsksBothQuestions`;
  - `TestRepoSkillTemplate`: 3 motores × 4 combinaciones, ≤25 líneas.
- `go-keyring` v0.2.8; `keyring.MockInit()` en los tests.
- Flags `--other-mcp yes|no` (no) y `--brave`. Se eliminaron `--web`, `--mcp-sources`, los multiselect, el catálogo con descripciones y `{{mcp_sources}}`. `Plan.BraveKey` es de tipo `sensitive`, que se imprime `***`.
- Decisiones aceptadas:
  - con "sí", las entradas `[mcp.x]` propias con contenido se conservan y siguen mandando;
  - declinar Brave en una reinstalación no revoca la key anterior (la desinstalación sí la borra).
- Ajuste del padre: `[mcp.x.env]` se admite sin `command` (pisa el env del cliente, para `key:ID`); `args` sin `command` sigue siendo error. Test `a_client_server_takes_its_token_from_a_key_reference`.

Docs: instalador.md — dos preguntas (otros MCP y Brave); la key va solo a `go-keyring` (`unicorn`/`UNICORN_KEY_BRAVE`) y `sources.toml` guarda el id; resumen final de fuentes; la skill sin nombres MCP.

## Aceptación
- `go vet ./... && go test ./...` en verde.
- Ningún archivo escrito por el instalador contiene el valor de la key (el test busca el valor en todo el directorio temporal).
