# Paso 02 — Integración en `release.yml`, scripts de build y documentación

**Cubre:** R7, R8, R10 · **Prerrequisitos:** 01

## Resultado visible

El workflow de release compila y verifica `npm/` en las tres plataformas y, tras publicar GitHub Releases, publica automáticamente los 7 paquetes en npm con `--provenance` (soportando `NPM_TOKEN` inicial y migración a OIDC Trusted Publishing sin tocar el YAML); `unicorn_build.ps1 --test` y `unicorn_build.sh --test` corren también los tests de `npm/`; y la documentación explica `npx @unicornhub/unicorn@latest`, los requisitos en Linux y la publicación automática.

## Contratos consumidos del Paso 01

- Tests: `node --test npm/test/*.test.mjs` (requiere Node.js 24, sin `npm ci`, salida 0 si todo pasa).
- Preparador: `node npm/prepare.mjs --version <vX.Y.Z> --dist <dir-artifacts> --out out/npm --checksums <dir-artifacts>/SHA256SUMS.txt`.
- Publicador: `node npm/publish.mjs --dir out/npm` (usa `npm view` y `npm publish --access public --provenance`, idempotente).

## Archivos afectados

- [.github/workflows/release.yml](../../../.github/workflows/release.yml):
  - En el job `test` (líneas 36–58): después de configurar Node 24, agregar un paso `node --test npm/test/*.test.mjs`.
  - Nuevo job `publish-npm`:
    - `needs: [package, release]`
    - `runs-on: ubuntu-latest`
    - `permissions: { contents: read, id-token: write }`
    - `actions/checkout@v6` (`persist-credentials: false`)
    - `actions/setup-node@v5` con `node-version: '24'` y `registry-url: 'https://registry.npmjs.org'`
    - `actions/download-artifact@v4` descargando `dist` (`merge-multiple: true`, idéntico al job `release`)
    - Generar `dist/SHA256SUMS.txt` desde `dist/*.sha256` (misma fórmula que `release`).
    - Autenticación dual: si `secrets.NPM_TOKEN` no está vacío, exportar `NODE_AUTH_TOKEN` para `setup-node`; si está vacío, limpiar la línea `_authToken` del `.npmrc` generado por `setup-node` (o no pasar `registry-url` con token vacío) para que npm 11 use OIDC Trusted Publishing sin fallar por `_authToken` vacío.
    - Ejecutar `node npm/prepare.mjs --version "$GITHUB_REF_NAME" --dist dist --out out/npm --checksums dist/SHA256SUMS.txt`.
    - Ejecutar `node npm/publish.mjs --dir out/npm`.
- [unicorn_build.ps1](../../../unicorn_build.ps1):
  - Agregar `Test-Npm` (ejecuta `node --test npm/test/*.test.mjs` desde `$repo`) y llamarlo en `Invoke-Build` cuando `$opt.Test` y `-not $opt.Core`.
  - Actualizar el texto de `--help` (`--test` incluye las pruebas de `npm/`).
- [unicorn_build.sh](../../../unicorn_build.sh):
  - Agregar `test_npm` (ejecuta `node --test "$repo"/npm/test/*.test.mjs`) y llamarlo en `main` cuando `$test` y `! $core`.
  - Actualizar el texto de `usage` (`--test` incluye las pruebas de `npm/`).
- [README.md](../../../README.md) y [README.ES.md](../../../README.ES.md):
  - Sección **Install** / **Instalación**: ofrecer `npx @unicornhub/unicorn@latest` como opción rápida (con nota breve de requisitos en Linux: glibc + GTK 4 / WebKitGTK 6.0) conservando el flujo manual de GitHub Releases + `SHA256SUMS.txt` inmediatamente debajo.
- [.litespec/docs/instalador.md](../../docs/instalador.md):
  - Sección «Compilación» y «Publicar una versión»: documentar las pruebas de `npm/` en `--test`, el job `publish-npm`, la configuración inicial única de `NPM_TOKEN` en GitHub Secrets y la migración opcional a Trusted Publishing (OIDC) una vez creados los 7 paquetes, más el estado pendiente de verificación real en npmjs.com en «Sin verificar».
- [AGENTS.md](../../../AGENTS.md):
  - Agregar `npm/` a la tabla **Repository** y `node --test npm/test/*.test.mjs` a la sección **Verification**.

**Continuidad y restricciones:**
- No agregar inputs obligatorios a `workflow_dispatch` en `release.yml`: el comando `gh workflow run release.yml --ref vX.Y.Z` debe seguir funcionando sin cambios.
- Mantener sin cambios el comportamiento de `--core` en `unicorn_build.ps1` y `unicorn_build.sh` (no debe exigir `node` ni correr tests de `npm/`).
- No inventar ni agregar flujos de pre-release (`@next`): el proyecto publica versiones continuas directo a `latest`.

## Tareas

- [x] Actualizar [.github/workflows/release.yml](../../../.github/workflows/release.yml) con el paso `node --test npm/test` en `test` y el nuevo job `publish-npm` (`needs: [package, release]`, autenticación dual `NPM_TOKEN`/OIDC, `--provenance`).
- [x] Actualizar [unicorn_build.ps1](../../../unicorn_build.ps1) y [unicorn_build.sh](../../../unicorn_build.sh) para correr `node --test npm/test` en `--test` (sin `--core`) y reflejarlo en `--help`.
- [x] Actualizar [README.md](../../../README.md) y [README.ES.md](../../../README.ES.md) con la instalación vía `npx @unicornhub/unicorn@latest` manteniendo GitHub Releases.
- [x] Actualizar [.litespec/docs/instalador.md](../../docs/instalador.md) (incluyendo «Sin verificar» para la primera publicación real en npmjs.com) y [AGENTS.md](../../../AGENTS.md).
- [x] Ejecutar las verificaciones del repositorio relevantes (tests de `npm/`, sintaxis de scripts y YAML).

## Aceptación y verificación

**Requeridas (automáticas):**
1. Sintaxis YAML válida en `.github/workflows/release.yml` y revisión de que `publish-npm` tiene `needs: [package, release]`, `permissions: id-token: write`, no escribe `_authToken=` vacío cuando `NPM_TOKEN` no existe y llama a `npm/prepare.mjs` + `npm/publish.mjs`.
2. `node --test npm/test/*.test.mjs` pasa en verde.
3. Revisión de `unicorn_build.ps1` (parseo PowerShell sin errores y `--help` actualizado) y `unicorn_build.sh` (`bash -n` si está disponible, o verificación equivalente, y `--help` actualizado); `--core` no depende de `node`.
4. `README.md`, `README.ES.md`, `.litespec/docs/instalador.md` y `AGENTS.md` coinciden en comando (`npx @unicornhub/unicorn@latest`), requisitos y flujo de release.

**Verificación diferida a cargo del usuario (en el próximo release real):**
- Configurar el secret `NPM_TOKEN` (Granular Access Token de `unicornhub`) en GitHub Secrets antes de disparar `gh workflow run release.yml --ref vX.Y.Z`, verificar la publicación de los 7 paquetes en npmjs.com con insignia de provenance y probar `npx @unicornhub/unicorn@latest`.

## Resultados y continuación

- **Estado:** `done` (21/12/2026)
- **Evidencia:**
  - `node --test npm/test`: **6/6 tests en verde** (descubrimiento por carpeta sin globs dependientes del shell).
  - Parseo de `unicorn_build.ps1` con `System.Management.Automation.Language.Parser::ParseFile`: **OK**, UTF-8 BOM (`EF BB BF`) preservado y `--help` actualizado.
  - Fin de línea LF (`CRLF=False`) verificado en `unicorn_build.sh` y en todos los archivos de `npm/` (`bash` no estaba en el PATH en Windows para `bash -n`; `release.yml` corre en `ubuntu-latest` y `macos-latest`).
  - Validación YAML de `.github/workflows/release.yml` con `yaml.safe_load`: **OK**.
  - Pendiente diferido al usuario (en el próximo release real): cargar `NPM_TOKEN` en GitHub Secrets, lanzar `gh workflow run release.yml --ref vX.Y.Z`, verificar la publicación con provenance en npmjs.com y probar `npx @unicornhub/unicorn@latest`.
- **Docs:** `.litespec/docs/instalador.md`, `README.md`, `README.ES.md`, `AGENTS.md` — documentan `npx @unicornhub/unicorn@latest` (Linux: `glibc`, GTK 4 y WebKitGTK 6.0), `node --test npm/test` en `--test` y el job automático `publish-npm` con soporte dual `NPM_TOKEN` / OIDC Trusted Publishing.
