# 05 · Solo se usa el Manager instalado; Actualizar

## Resultado

- **Sin instalación** (no existe `~/.unicorn/bin/unicorn[.exe]`): el asistente instala, como hoy. Ya no tiene los switches de PATH y acceso directo.
- **Con instalación, ejecutando otro `unicorn-manager`** (por ejemplo, el descargado): en lugar del administrador aparece una pantalla única, **Actualizar**. Muestra la versión instalada y la de este Manager, y tiene un botón **Actualizar** (o **Reinstalar** si la versión es igual o más vieja, con un aviso). El resto de la app no se puede usar desde ese ejecutable.
- **Actualizar:**
  1. corre `Reapply`: frena el daemon, pisa `bin/unicorn[.exe]` y `bin/unicorn-manager[.exe]` y vuelve a aplicar skill, hooks y modelos con lo elegido;
  2. abre `~/.unicorn/bin/unicorn-manager[.exe]`, desprendido;
  3. cierra este ejecutable.
- **Si el Manager instalado está abierto** (en Windows no se puede pisar), la pantalla pide cerrarlo y reintentar.
- **PATH y acceso directo siempre:** `install` agrega `<home>/bin` al PATH (eso cubre `unicorn` y `unicorn-manager`) y crea el acceso directo en el **Escritorio** y en el menú del sistema. Configuración ya no tiene esos dos interruptores. Desinstalar quita los dos accesos directos.

## Contexto

- `App.svelte`: `app.setup = !app.state?.installed` elige entre el asistente y el administrador. `state.go` `currentState`: `Installed`, `OnPath` (`onPath(env)`), `Shortcut` (`hasShortcut(env)`) y `managerVersion`.
- `binary.go` `copySelf(home, self, lang)`: copia `self` a `bin/<managerName()>` si no es el mismo (`samePath`). `env.self` es la ruta del ejecutable actual.
- `service.go`: `Reapply()` (reinstala con lo elegido), `SetPath(on)` y `SetShortcut(on)` (se borran), `run(lang, fn)`.
- `plan.go`: `Plan.AddPath` y `Plan.Shortcut` (se borran), `newPlan(req…)`, `ApplyRequest`.
- `install.go`: `if plan.AddPath { addToUserPath }` y `if plan.Shortcut { createShortcut(env, manager, ui) }`.
- `shortcut*.go`: `createShortcut` crea uno, en `env.shortcutDir` (`defaultShortcutDir`: Menú Inicio, `$XDG_DATA_HOME/applications` o `~/Applications`). `uninstall.go` lo quita desde el registro.
- `env.version`: la versión del `unicorn` instalado (`unicorn --version`). `main.version`: la de este Manager.
- Frontend: `views/Wizard.svelte` (switches en ~128-133), `views/Settings.svelte` (interruptores en ~45-52), `lib/actions.ts` (`setPath`, `setShortcut`) y `emptyDraft()` (`addPath`, `shortcut`).

## Decisiones

- **`State` nuevo:**
  - `Foreign bool`: hay instalación y `env.self` no es `bin/<managerName()>` (`samePath`, como `copySelf`).
  - `InstalledVersion string`: `env.version`, vacía si no se pudo leer.
  - `App.svelte`: `foreign` → `<Update />` (new `views/Update.svelte`); sin instalación → asistente; si no → administrador.
- **`Update()` (servicio, new):** `Reapply()`. Si sale bien, lanza el Manager instalado desprendido (helper `startDetached` u otro equivalente que exista, sin consola) y cierra la app desde Go. Si la copia falla porque el archivo está en uso, el error lo dice («Cerrá el Unicorn Manager instalado y probá de nuevo»).
- **Comparar versiones:** semver simple (`vX.Y.Z`; `dev` cuenta como más nueva y no se recomienda). Si es igual o menor, el botón dice «Reinstalar» y el texto lo aclara.
- **Acceso directo en el Escritorio:**
  - Windows: carpeta Desktop del usuario (`SHGetKnownFolderPath(FOLDERID_Desktop)`, que respeta la redirección a OneDrive) con el mismo `.lnk`.
  - Linux: `XDG_DESKTOP_DIR` (de `user-dirs.dirs`; si no, `~/Desktop`) con el mismo `.desktop`, marcado como ejecutable.
  - macOS: un alias en `~/Desktop` al `.app` de `~/Applications`.
  - Las dos rutas quedan en el registro, para la desinstalación.
  - `environment` suma `desktopDir`, inyectable en los tests.
- **Sin retrocompatibilidad:** se borran `AddPath`, `Shortcut`, `SetPath`, `SetShortcut`, sus bindings, sus tests y los switches. `State.Shortcut` y `State.OnPath` quedan solo para diagnóstico, si los usa `diagnostics`; si no, se borran.
- **Orden con 03:** `Update.svelte` no tiene borrador, así que el aviso de cambios sin aplicar no interviene. `WindowClosing` sigue como lo deje 03.

## Tareas

- [x] Go: `State.Foreign` e `InstalledVersion`; `Update()`; lanzar el Manager instalado y cerrar.
- [x] Go: PATH y acceso directo siempre en `install`; `desktopDir` en `environment`; Escritorio en `shortcut_{windows,linux,darwin}.go`, registro y desinstalación.
- [x] Go: borrar `Plan.AddPath`/`Shortcut`, `SetPath`/`SetShortcut` y `TestSetShortcutAndPathToggle`. Tests nuevos:
  - `Foreign` con `self` distinto y con `self` igual;
  - `Update` copia los dos binarios, en una carpeta temporal;
  - la comparación de versiones;
  - el Escritorio en Linux con `XDG_DESKTOP_DIR`;
  - el acceso directo en el Escritorio siempre creado y borrado al desinstalar.
- [x] Regenerar y versionar los bindings TS.
- [x] Frontend: new `views/Update.svelte`; `App.svelte` elige la pantalla; quitar los switches de `Wizard.svelte` y `Settings.svelte`, más `setPath`, `setShortcut` y `draft.addPath`/`shortcut`.
- [x] Docs: `instalador.md` (flujo, Servicio, PATH y acceso directo, tests), `estado.md` (acceso directo en el Escritorio) y README es/en si nombran las opciones.

## Aceptación

- Requerido: `gofmt -l .`, `go vet ./...`, `go test ./...`, `npm run check` y `npm run build`.
- Usuario (Windows):
  - Con Unicorn instalado, abrir un `unicorn-manager.exe` recién compilado desde `out/`: aparece solo «Actualizar», con las dos versiones.
  - Actualizar: se pisan `~/.unicorn/bin/unicorn.exe` y `unicorn-manager.exe` (fecha nueva), se abre el instalado y se cierra el de `out/`.
  - Con el Manager instalado abierto, Actualizar pide cerrarlo.
  - Instalación nueva: el acceso directo queda en el Escritorio y en el Menú Inicio, y `unicorn` y `unicorn-manager` andan en una terminal nueva.
  - Desinstalar quita los dos accesos directos.

## Estado: done (2026-12-07)

- Checks: `go test ./...` ok, con tests nuevos `TestForeignManagerOnlyUpdatesAndCopiesBothBinaries`, `TestCompareVersions` y `TestXdgDesktopDir`, más `TestUninstallRemovesBothShortcuts` y los conteos del registro actualizados (2 accesos directos). `gofmt` y `go vet` ok. Bindings regenerados. `npm run check` y `npm run build` ok.
- Ajustes técnicos:
  - macOS usa el mismo `.app` mínimo en `~/Desktop` en lugar de un alias; es más simple y se borra igual.
  - `State.OnPath` y `State.Shortcut` se borraron. Diagnóstico suma `desktop`.
  - Los interruptores también estaban en Resumen (Acceso rápido) y se quitaron.
  - La ventana cierra sola cuando `Update()` sale bien (`app.closeNow`).

Docs: instalador.md › Flujo, PATH y acceso directo, y Tests; estado.md; README es/en. Solo se usa `bin/unicorn-manager`; otro ejecutable con una instalación solo actualiza (`State.Foreign`, `Update`). PATH y accesos directos (menú y Escritorio) son obligatorios.
