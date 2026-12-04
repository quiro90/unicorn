# 06 Instalador

**Resultado:** el instalador deja todo a nivel usuario, sin permisos de administrador. Configura los perfiles elegidos de Claude Code y Codex y las API en dos etapas, y se queda instalado para modificar o desinstalar.

## Contrato

### Flujo

1. Idioma.
2. **Detectar** si el usuario ya tiene unicorn (`~/.unicorn/`, registro): sí → ofrecer modificar (API, clientes, perfiles) o desinstalar; no → instalación nueva.
3. **Programas en el home** (como hoy): binario en `~/.unicorn/bin/` y PATH del usuario (`binary.go`, `path_*.go`), potion en `~/.unicorn/models/` (siempre, sin pregunta de motor) y la copia del instalador en `~/.unicorn/bin/`.
4. **Clientes:** hook donde se pueda (tabla `hookSpecs`) y **la skill siempre**, en todos.
5. **Perfiles:** con más de un perfil de Claude Code o de Codex, se eligen en cuáles van hooks y skill.
   - Claude Code: como hoy (`clients.go::claudeProfiles`, `wizard.go::chooseProfiles`).
   - Codex (nuevo): carpetas `~/.codex*` con `config.toml` (mismo criterio que `.claude*`); los hooks van a `<perfil>/hooks.json` y la skill a su carpeta de skills. Supuesto a confirmar en el paso 00: cómo marca Codex un perfil (`CODEX_HOME`).
6. **Etapa inteligente:** casillas en orden Brave Answers, Google Gemini, Perplexity, OpenAI, Grok, con el aviso de abajo. Por cada una marcada: la indicación y la URL oficial (del paso 00) en texto copiable, y la clave enmascarada.
7. **Etapa de búsqueda:** casillas Brave Search y Perplexity Search. Si el proveedor ya tiene una clave de la etapa anterior, Enter la reutiliza; si no, se puede poner otra.
8. Clave vacía en un alta → confirmar omitir o reintentar. En una modificación, Enter conserva la clave guardada y la selección se precarga.
9. Confirmar el plan, guardar y mostrar el resumen: por cliente y perfil, `hook + skill` o `skill`; por proveedor, activo o no.

Aviso de la etapa inteligente (en el idioma elegido):

> El uso gratuito depende de los términos de cada proveedor. Algunos ofrecen un cupo limitado que puede renovarse. Si te interesa, revisá las condiciones y activalo en tu cuenta. La disponibilidad y el funcionamiento dependen del proveedor.

Ayudas por proveedor (ajustar con el paso 00):

- **Brave:** Answers usa el plan de IA y Search el plan de búsqueda; ambos piden tarjeta y dan crédito mensual limitado. [Panel de Brave](https://api-dashboard.search.brave.com/app/keys)
- **Google Gemini:** clave del proyecto en Google AI Studio; algunos modelos incluyen búsqueda con Google dentro del cupo gratuito. [Claves de Gemini](https://aistudio.google.com/apikey)
- **Perplexity:** clave de API; el uso depende del saldo y las tarifas. [Alta de Perplexity](https://docs.perplexity.ai/docs/getting-started/quickstart)
- **OpenAI:** clave de proyecto; la búsqueda web se factura en la cuenta de API. [Claves de OpenAI](https://platform.openai.com/api-keys)
- **Grok (xAI):** clave en la consola; búsqueda y tokens según la facturación. [Consola de xAI](https://console.x.ai/)

### Claves y registro

- Secretos solo en el almacén seguro del usuario (`installer/keys.go`, `go-keyring`). Ningún secreto en archivos, registro, argumentos, logs ni resumen. Si el almacén falla: avisar y seguir sin esa clave.
- Cada proveedor tiene su propio id (el que unicorn busca por defecto); reutilizar la clave de la otra etapa es copiarla bajo el id del segundo. Así el instalador no escribe `[web.keys]` y quitar un proveedor borra solo su clave (ver Hecho).
- Registro (`installer/registry.go`): un solo alcance, el usuario; `Scope` y `Root` dejan de existir.

### Copia del instalador y desinstalación

- La copia en `~/.unicorn/bin/` y una ejecutada desde otra carpeta detectan la instalación y ofrecen modificar o desinstalar. Una modificación conserva lo que no se tocó.
- **Desinstalar** quita todo lo del usuario: binario, potion, configuración, hooks y skill de cada perfil, claves y la copia. En Windows, la copia se borra a sí misma al terminar.
- Modo desatendido: flags para todo lo anterior (clientes, perfiles, proveedores con id de clave, desinstalar), documentados en `instalador.md`.

## Tareas

- [x] Lo que vino del paso 01: borrar `--scope`, `--project`, `scopeProject`, `--agents-md`, `agents.go` y sus tests, la elección de motor (`engineQwen`, `engineNone`), `--rerank` y `qwen` de `models.json`.

- [x] Instalación nueva o modificación, potion siempre, copia en `~/.unicorn/bin/` (`install.go`, `models.go`, `plan.go`, `wizard.go`).
- [x] Hooks y skill siempre, por perfil (`hooks.go`, `skill.go`, `clients.go`).
- [x] Perfiles de Codex (nuevo) junto a los de Claude Code.
- [x] Las dos etapas de API con ayudas, claves y reutilización (`wizard.go`, `keys.go`, `unicorn_toml.go`).
- [x] Modificar y desinstalar desde la copia (`registry.go`, `uninstall.go`).
- [x] Flags del modo desatendido (`options.go`).
- [x] Tests: selección múltiple y orden; cancelar a mitad; clave vacía; reutilizar la clave de Brave; claves independientes; modificar conserva lo no tocado; dos perfiles de Claude Code y dos de Codex (solo los elegidos); hook + skill en un cliente con hook; desinstalar todo; ningún secreto en archivos escritos.

## Aceptación

- `go vet ./...` y `go test ./...` en verde.
- A mano en Windows (usuario, sin permisos de administrador): instalar, modificar desde la copia (cambiar solo un proveedor), desinstalar.

## Hecho

- Limpieza del paso 01: sin `--scope`, `--project`, `--engine`, `--rerank`, `--brave`, `--agents-md`; borrados `agents.go` y su test; `models.json` y `models.go` solo con potion (sin elegir motor ni ofrecer borrar modelos); el instalador ya no escribe `config.toml` (unicorn lo lee si existe, con sus valores por defecto).
- `options.go`: `--lang`, `--clients`, `--answers`, `--search`, `--no-path`, `--yes`, `--plain`, `--uninstall`. `--answers ""` es "ninguna"; con `--yes` la clave sale de la variable `UNICORN_KEY_…` de cada proveedor o se conserva la guardada.
- `providers.go`: la tabla de las dos etapas (orden, id de clave, ayuda ES/EN y URL oficial) y `account` para reutilizar entre etapas (Brave, Perplexity).
- `wizard.go`: idioma → si ya está instalado (binario en `~/.unicorn/bin`), modificar o desinstalar → clientes (precargados del registro) → perfiles de Claude Code y de Codex (si hay más de uno) → etapa inteligente → etapa de búsqueda → confirmar. En cada etapa vienen marcados los proveedores con clave guardada; Enter conserva la clave o reutiliza la de la otra etapa de la misma cuenta; sin clave, confirma omitir.
- `install.go`: binario, copia del instalador (`binary.go::copySelf`, `~/.unicorn/bin/unicorn-installer[.exe]`), `unicorn.toml` solo con `[ui] language`, PATH, potion, claves, skill para todos los clientes, hooks por perfil y, al final, `pruneDeselected` quita la skill y los hooks registrados que esta vez no se escribieron.
- `keys.go`: guarda la clave de cada elegido bajo su id y borra las de los no elegidos. **Desvío del contrato:** en lugar de ids compartidos en `[web.keys]`, cada proveedor usa su id por defecto y reutilizar copia la clave. Motivo: con un id compartido, quitar Perplexity (respuestas) dejaba su clave para Perplexity Search y unicorn la seguía encontrando bajo el id por defecto.
- `clients.go`: `codexProfiles` (`$CODEX_HOME` o `~/.codex` y cada `~/.codex*` con `config.toml`); hooks de Codex en `<perfil>/hooks.json`; la skill de Codex sigue en `~/.agents/skills`. `hooks.go`/`skill.go`: sin alcance de proyecto; todos reciben la skill.
- `registry.go`/`uninstall.go`: sin `Scope` ni `Root`; desinstalar detecta skill y hooks en todos los perfiles y las claves de todos los proveedores, y borra `~/.unicorn`. En Windows, si corre la copia de `~/.unicorn/bin`, `selfremove_windows.go` programa `rmdir` con un `cmd` desacoplado.
- Tests reescritos (`install_test`, `options_test`, `keys_test`, `hooks_test`, `skill_test`, `uninstall_test`, `models_test`): orden de proveedores, reutilizar la clave de Brave en el asistente, clave sin variable con `--yes`, quitar un proveedor borra su clave, modificar quita clientes y perfiles desmarcados, dos perfiles de cada cliente (solo los elegidos), hook + skill, desinstalar todo, ningún secreto en archivos ni en la salida, copia del instalador.
- Verificación: `go vet ./...` y `go test ./...` en verde. Falta la prueba a mano en Windows (instalar, modificar desde la copia, desinstalar).

Docs: instalador (flujo, flags, claves por proveedor, copia y desinstalación).
