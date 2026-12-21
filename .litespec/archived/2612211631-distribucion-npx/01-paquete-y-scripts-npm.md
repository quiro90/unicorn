# Paso 01 — Paquete npm, lanzador, preparador, publicador y tests

**Cubre:** R1, R2, R3, R4, R5, R6, R9 · **Prerrequisitos:** ninguno

## Resultado visible

Existe el subsistema autocontenido `npm/` en Node.js puro (sin `node_modules` ni dependencias externas) capaz de:
- resolver y lanzar `unicorn-manager[.exe]` desde el paquete de plataforma correspondiente al ejecutar `npx @unicornhub/unicorn@latest`,
- armar los 7 paquetes listos para publicar en `out/npm/` a partir de los 6 archivos `.zip`/`.tar.gz` de release validando versión y SHA-256,
- publicarlos en orden seguro e idempotente (6 plataformas → `@unicornhub/unicorn`) con `--access public --provenance`,
- y verificarse de punta a punta con `node --test npm/test/*.test.mjs` en Windows, Linux y macOS.

## Archivos y contratos

**Nuevos (todos `.mjs`, sin `package.json` raíz ni `node_modules`):**
- `npm/lib/platforms.mjs` — tabla única de los 6 targets y helpers puros de detección y validación:
  - `PLATFORMS`: lista de los 6 targets con `{ releaseName, packageName, os, cpu, libc, binaryName, archiveExt }`:
    - `windows-amd64` → `@unicornhub/unicorn-win32-x64` (`os: ["win32"]`, `cpu: ["x64"]`, `binaryName: "unicorn-manager.exe"`, `archiveExt: ".zip"`)
    - `windows-arm64` → `@unicornhub/unicorn-win32-arm64` (`os: ["win32"]`, `cpu: ["arm64"]`, `binaryName: "unicorn-manager.exe"`, `archiveExt: ".zip"`)
    - `linux-amd64` → `@unicornhub/unicorn-linux-x64` (`os: ["linux"]`, `cpu: ["x64"]`, `libc: ["glibc"]`, `binaryName: "unicorn-manager"`, `archiveExt: ".tar.gz"`)
    - `linux-arm64` → `@unicornhub/unicorn-linux-arm64` (`os: ["linux"]`, `cpu: ["arm64"]`, `libc: ["glibc"]`, `binaryName: "unicorn-manager"`, `archiveExt: ".tar.gz"`)
    - `darwin-amd64` → `@unicornhub/unicorn-darwin-x64` (`os: ["darwin"]`, `cpu: ["x64"]`, `binaryName: "unicorn-manager"`, `archiveExt: ".tar.gz"`)
    - `darwin-arm64` → `@unicornhub/unicorn-darwin-arm64` (`os: ["darwin"]`, `cpu: ["arm64"]`, `binaryName: "unicorn-manager"`, `archiveExt: ".tar.gz"`)
  - `MAIN_PACKAGE = "@unicornhub/unicorn"`, `BIN_NAME = "unicorn-manager"`, `REPO_URL = "https://github.com/quiro90/unicorn.git"`, `RELEASES_URL = "https://github.com/quiro90/unicorn/releases"`.
  - `resolvePlatform(platform, arch)` y `hasGlibc(report)`.
- `npm/bin/unicorn-manager.mjs` — ejecutable con shebang `#!/usr/bin/env node` (LF):
  - Importa `npm/lib/platforms.mjs` (en el paquete publicado queda como `../lib/platforms.mjs`) y lee su versión desde `../package.json`.
  - Exporta una función `run(argv, deps)` testeable (con `platform`, `arch`, `glibc`, `resolvePkg`, `spawn`, `stdout`, `stderr`, `version` inyectables) y solo ejecuta `main()` cuando se invoca directamente.
  - Comportamiento:
    - `--version` / `-v` → imprime `@unicornhub/unicorn v<version>` y retorna 0.
    - `--help` / `-h` → imprime uso breve (`npx @unicornhub/unicorn@latest`) y enlace a releases, retorna 0.
    - Cualquier otro argumento → escribe error claro en `stderr` (sin abrir ventana ni reenviar flags al binario Go) y retorna 1.
    - Sin argumentos → resuelve el paquete de plataforma, verifica existencia del binario y ejecuta `spawnSync(binaryPath, [], { stdio: "inherit" })` sin `shell: true`; propaga `status` (o `128 + signal` si terminó por señal; si `error` al lanzar, escribe el detalle en `stderr` y retorna 1).
    - Si la plataforma no está en `PLATFORMS` o falla al resolver el paquete opcional → escribe un error claro en `stderr` indicando `platform/arch`, si faltó `glibc` (p. ej. Linux musl/Alpine) o el paquete opcional (`--no-optional`), y el enlace a GitHub Releases; retorna 1.
- `npm/prepare.mjs` — CLI `node npm/prepare.mjs --version vX.Y.Z --dist <carpeta> [--out <carpeta>] [--checksums <archivo>]`:
  - Exporta `preparePackages(options)` para pruebas unitarias.
  - Valida formato de `--version` (`vX.Y.Z`) y que coincida con `[workspace.package].version` de [Cargo.toml](../../../Cargo.toml) (misma regla que `Resolve-Version` en [unicorn_build.ps1](../../../unicorn_build.ps1#L160-L171)).
  - Si se pasa `--checksums` (o existe `SHA256SUMS.txt` en `--dist`), verifica el SHA-256 de los 6 archivos antes de extraer.
  - Extrae `unicorn-manager[.exe]` de cada archivo:
    - `.tar.gz`: `tar -xzf` (disponible en Windows, Linux y macOS).
    - `.zip`: lector ZIP mínimo en Node puro (`node:zlib` `inflateRawSync`, soporta Store/Deflate) para no depender de `unzip` ni PowerShell en CI multiplataforma.
  - Aplica `chmodSync(..., 0o755)` a los binarios Unix (`linux-*`, `darwin-*`) y al lanzador `bin/unicorn-manager.mjs`.
  - Genera en `out/npm/` (limpiando primero el destino):
    - 6 carpetas `<releaseName>/` (`package.json` con `name`, `version`, `os`, `cpu`, `libc` en Linux, `files: ["bin/", "LICENSE"]`, `license: "MIT"`, `repository`, `preferUnplugged: true`, más `bin/unicorn-manager[.exe]` y `LICENSE`).
    - 1 carpeta `unicorn/` (`package.json` de `@unicornhub/unicorn` con `version`, `bin: { "unicorn-manager": "bin/unicorn-manager.mjs" }`, `files: ["bin/", "lib/", "LICENSE", "README.md"]`, `engines: { "node": ">=18" }`, `optionalDependencies` con los 6 paquetes en la misma versión exacta, `license: "MIT"`, `repository`, sin `dependencies` ni `scripts`; copia `bin/unicorn-manager.mjs`, `lib/platforms.mjs`, `LICENSE` y `README.md`).
- `npm/publish.mjs` — CLI `node npm/publish.mjs --dir <carpeta-npm> [--dry-run] [--provenance|--no-provenance]`:
  - Exporta `publishPackages(options)` con `exec` inyectable para pruebas sin red.
  - Orden fijo: los 6 paquetes de plataforma (`PLATFORMS`) primero y `@unicornhub/unicorn` al final.
  - Antes de publicar cada paquete consulta `npm view <name>@<version> version` (en caso de existir exactamente esa versión, registra que se omite y continúa; ante error de red u otro distinto de `E404`, falla).
  - Publica con `npm publish --access public --provenance` (siempre directo a `latest`, sin dist-tag de pre-release). Con `--dry-run` imprime el plan sin ejecutar `npm publish`.
- `npm/test/npm.test.mjs` (o archivos por módulo en `npm/test/*.test.mjs`) — pruebas con `node:test` y `node:assert/strict`.

**Referenciados (solo lectura en este paso):**
- [Cargo.toml](../../../Cargo.toml) (`[workspace.package].version`)
- [LICENSE](../../../LICENSE), [README.md](../../../README.md)

**Restricciones locales y supuestos:**
- Todo el texto visible al usuario en `bin/unicorn-manager.mjs` (ayuda, errores) va en inglés, coherente con `AGENTS.md` y el CLI de Unicorn; los comentarios internos del código van en español, coherente con `architecture.md`.
- Fin de línea LF en `npm/bin/unicorn-manager.mjs` (crítico para que el shebang `#!/usr/bin/env node` funcione en Linux y macOS; el resto de archivos `npm/` también en LF).
- Supuesto: `preferUnplugged: true` en los paquetes de plataforma (estándar para binarios nativos con Yarn PnP, inofensivo para npm/pnpm).

## Tareas

- [x] Crear `npm/lib/platforms.mjs` con la tabla única de los 6 targets, metadatos compartidos y helpers `resolvePlatform` / `hasGlibc`.
- [x] Crear `npm/bin/unicorn-manager.mjs` (shebang LF) con `run()` testeable, manejo de `--version`/`--help`/flags desconocidos, detección de plataforma/glibc/paquete ausente y ejecución `spawnSync` sin `shell: true`.
- [x] Crear `npm/prepare.mjs` con validación de versión contra `Cargo.toml`, verificación de `SHA256SUMS.txt`, extracción portable de `.tar.gz` y `.zip` (Node puro con `node:zlib`), permisos `0755` en Unix y generación de los 7 paquetes en `out/npm/`.
- [x] Crear `npm/publish.mjs` con orden plataforma → principal, omisión idempotente de versiones ya publicadas (`E404` vs existente), `--access public --provenance` directo a `latest` y modo `--dry-run`.
- [x] Crear la suite de tests en `npm/test/*.test.mjs` cubriendo:
  - resolución de las 6 plataformas y rechazo de plataformas/arquitecturas desconocidas,
  - mensajes de error para Linux sin `glibc` y paquete opcional ausente (`--no-optional`),
  - `--version`, `--help`, rechazo de flags desconocidos y propagación de código de salida ejecutando un binario/script falso,
  - `prepare.mjs` de punta a punta con `.zip` y `.tar.gz` sintéticos + `SHA256SUMS.txt` válido e inválido + versión incompatible con `Cargo.toml` + verificación de metadatos (`os`/`cpu`/`libc`/`bin`/`optionalDependencies`/`files`, sin `postinstall`) y permisos `0755` en Unix,
  - `publish.mjs` con ejecutor simulado (orden exacto de los 7 paquetes, argumentos `--access public --provenance`, omisión de versiones ya existentes, fallo en error distinto de `E404` y `--dry-run`).
- [x] Ejecutar `node --test npm/test/*.test.mjs` y una prueba local de empaquetado con `npm pack --dry-run` sobre paquetes generados en una carpeta temporal.

## Aceptación y verificación

**Requeridas (automáticas):**
1. `node --test npm/test/*.test.mjs` pasa al 100 % sin acceso a red ni escritura fuera de carpetas temporales.
2. En el paquete generado `@unicornhub/unicorn`:
   - `bin` es `{ "unicorn-manager": "bin/unicorn-manager.mjs" }` (no `"unicorn"`),
   - `optionalDependencies` lista los 6 `@unicornhub/unicorn-*` con la versión exacta de `Cargo.toml`,
   - no existen `dependencies` ni `scripts.postinstall`.
3. `npm pack --dry-run` sobre un paquete de plataforma y sobre `@unicornhub/unicorn` generados en prueba temporal incluye únicamente los archivos esperados (`bin/`, `lib/`, `LICENSE`, `README.md`, `package.json`).
4. `npm/bin/unicorn-manager.mjs` tiene fin de línea LF (`\n`, sin `\r\n`).

**Opcional (local con binario real si existe `out/unicorn-manager.exe`):**
- Probar manualmente que `node` invocando el paquete preparado localmente con `out/unicorn-manager.exe` abre la ventana de Unicorn Manager y termina al cerrarla.

## Resultados y continuación

- **Estado:** `done` (21/12/2026)
- **Evidencia:**
  - `node --test npm/test/*.test.mjs` (Node v26.8.1, npm 12.0.2, Windows): **6/6 tests en verde**, sin advertencias, incluyendo `npm pack --dry-run --json` sobre `@unicornhub/unicorn` y `@unicornhub/unicorn-win32-x64` generados en carpeta temporal, validación de shebang LF y verificación de `bin: { "unicorn-manager": ... }`.
  - Verificación extra de `extractZipEntry` contra un `.zip` generado por PowerShell `Compress-Archive`: **OK**.
- **Decisiones durante la ejecución:**
  - En Windows (`npm/publish.mjs` y tests), se invoca `npm-cli.js` directamente con `process.execPath` (con respaldo `cmd.exe /d /s /c npm`) para evitar `DEP0190` (`shell: true` con argumentos en Node 24+).
  - En `npm/bin/unicorn-manager.mjs`, el guard `isMainModule()` compara `realpathSync` para funcionar también cuando se ejecuta por symlink desde `node_modules/.bin/`.
- **Docs:** `.litespec/docs/instalador.md` — `npm/` (Node puro sin `node_modules`) define la tabla de 6 plataformas en `npm/lib/platforms.mjs`, el lanzador `npm/bin/unicorn-manager.mjs` (expuesto como `bin: unicorn-manager` para no pisar `unicorn`), el preparador `npm/prepare.mjs` (valida `Cargo.toml` y `SHA256SUMS.txt`, extrae `.zip` en Node puro y `.tar.gz` con `tar`, aplica `0755` en Unix) y el publicador idempotente `npm/publish.mjs` (`--access public --provenance`).
