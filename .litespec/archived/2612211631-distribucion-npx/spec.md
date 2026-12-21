# Distribución de Unicorn Manager por npx (`@unicornhub/unicorn`)

Estado `done` · Explore confirmado, implementado y archivado el 21/12/2026

## Objetivo

Permitir instalar y abrir Unicorn Manager con un solo comando (`npx @unicornhub/unicorn@latest` / `npx @unicornhub/unicorn`) usando paquetes nativos por plataforma en npm con `--provenance`, manteniendo a GitHub Releases y al Manager actual como única fuente de instalación de CLI, skills, hooks y modelos Blink.

## Alcance

**Entra:**
- Nuevo directorio `npm/` (Node.js puro, sin dependencias externas ni `node_modules`) con:
  - Tabla única de plataformas (`npm/lib/platforms.mjs`) para los 6 targets que ya compila CI (`win32/linux/darwin` × `x64/arm64`).
  - Lanzador ejecutable (`npm/bin/unicorn-manager.mjs`) que resuelve el paquete opcional de la plataforma actual, maneja `--version`/`--help`, rechaza flags desconocidos y ejecuta `unicorn-manager[.exe]`.
  - Preparador de paquetes (`npm/prepare.mjs`) que toma los archivos `.zip`/`.tar.gz` (y verifica `SHA256SUMS.txt` si se pasa), valida la versión contra [Cargo.toml](../../../Cargo.toml) y genera en `out/npm/` los 7 paquetes listos para `npm publish` (los 6 de plataforma + `@unicornhub/unicorn`).
  - Publicador idempotente (`npm/publish.mjs`) que publica primero los 6 paquetes de plataforma y luego `@unicornhub/unicorn` directamente en `latest` con `--access public --provenance`, omitiendo versiones ya publicadas para permitir reintentos seguros en CI.
  - Pruebas automatizadas con `node --test` (`npm/test/`).
- Extensión de [.github/workflows/release.yml](../../../.github/workflows/release.yml):
  - Correr `node --test npm/test/*.test.mjs` en el job `test`.
  - Nuevo job `publish-npm` (`needs: [package, release]`, `ubuntu-latest`, `permissions: contents: read, id-token: write`) que descarga los 6 artifacts, arma los paquetes con `npm/prepare.mjs` y publica con `npm/publish.mjs` (compatible con `NPM_TOKEN` inicial y con Trusted Publishing OIDC sin secretos).
- Integración de `node --test npm/test/*.test.mjs` en [unicorn_build.ps1](../../../unicorn_build.ps1) y [unicorn_build.sh](../../../unicorn_build.sh) bajo `--test` (sin `--core`).
- Actualización de documentación: [README.md](../../../README.md), [README.ES.md](../../../README.ES.md), [.litespec/docs/instalador.md](../../docs/instalador.md) y [AGENTS.md](../../../AGENTS.md) (sección de verificación/repositorio si aplica).

**Fuera de alcance:**
- Cambios en el núcleo Rust (`crates/`) o en Unicorn Manager (`installer/backend/`, `installer/frontend/`).
- Modo terminal/headless en Go (queda como mejora futura independiente).
- Empaquetar los modelos Blink (~318 MB) en npm (siguen descargándose desde el Manager con verificación SHA-256).
- Usar `npx` dentro de los hooks de los agentes (los hooks siguen invocando el binario nativo instalado `~/.unicorn/bin/unicorn`).
- Publicación efectiva en npm durante la implementación (el usuario configura el token/OIDC y dispara `release.yml` cuando decida sacar versión).

## Continuidad

- `extend` · `required`: [.github/workflows/release.yml](../../../.github/workflows/release.yml) (mantiene intactos el disparo `gh workflow run release.yml --ref vX.Y.Z`, las verificaciones de Rust/frontend/Go, los 6 paquetes y `SHA256SUMS.txt` en GitHub Releases), [unicorn_build.ps1](../../../unicorn_build.ps1) y [unicorn_build.sh](../../../unicorn_build.sh) (mantienen flags y salidas actuales en `out/`), [README.md](../../../README.md), [README.ES.md](../../../README.ES.md) e [.litespec/docs/instalador.md](../../docs/instalador.md) (mantienen las instrucciones de GitHub Releases junto a la vía `npx`).
- `new` · `not-applicable`: carpeta `npm/` y los 7 paquetes npm bajo el scope `@unicornhub`.
- Sin migraciones, sin formatos heredados y sin cambios en `~/.unicorn` ni en los 17 clientes.

## Requisitos

- **R1.** `npm/lib/platforms.mjs` define en un solo lugar el mapeo entre los 6 targets de release (`windows-amd64`, `windows-arm64`, `linux-amd64`, `linux-arm64`, `darwin-amd64`, `darwin-arm64`) y los 6 paquetes npm (`@unicornhub/unicorn-win32-x64`, `@unicornhub/unicorn-win32-arm64`, `@unicornhub/unicorn-linux-x64`, `@unicornhub/unicorn-linux-arm64`, `@unicornhub/unicorn-darwin-x64`, `@unicornhub/unicorn-darwin-arm64`), su `os`, `cpu`, `libc` (`["glibc"]` en Linux) y nombre de binario (`unicorn-manager.exe` en Windows, `unicorn-manager` en Unix).
- **R2.** El paquete principal `@unicornhub/unicorn` declara `"bin": { "unicorn-manager": "bin/unicorn-manager.mjs" }`, `"optionalDependencies"` con los 6 paquetes de plataforma en la misma versión exacta, `"engines": { "node": ">=18" }`, `"license": "MIT"`, `"repository"` hacia `https://github.com/quiro90/unicorn.git`, y no tiene dependencias de runtime ni scripts `postinstall`.
- **R3.** Al ejecutar `npx @unicornhub/unicorn` sin argumentos, `bin/unicorn-manager.mjs` resuelve el binario del paquete de plataforma actual y lo ejecuta con `spawnSync` (`stdio: "inherit"`, sin `shell: true`), propagando el código de salida (o señal). Con `--version`/`-v` imprime `@unicornhub/unicorn v<versión>` y sale con 0; con `--help`/`-h` muestra uso breve y sale con 0; ante flags desconocidos informa error por `stderr` y sale con código distinto de 0 sin abrir la ventana ni pasar flags internos al binario Go.
- **R4.** Si la plataforma/arquitectura no está soportada o falta el paquete opcional correspondiente (por ej. Linux `musl` o instalación con `--no-optional`), `bin/unicorn-manager.mjs` devuelve un error claro en `stderr` con el SO/arquitectura detectados, la causa probable y el enlace a GitHub Releases, saliendo con código distinto de 0.
- **R5.** `npm/prepare.mjs` recibe `--version vX.Y.Z` y la carpeta con los 6 paquetes `.zip`/`.tar.gz` (más `SHA256SUMS.txt` opcional), rechaza versiones que no coincidan con `[workspace.package].version` en [Cargo.toml](../../../Cargo.toml), valida los hashes SHA-256 si se proveen, extrae el binario de cada archivo, aplica permiso ejecutable `0755` a los binarios Unix y genera los 7 paquetes listos en `out/npm/` (copiando `LICENSE` en todos y `README.md` en el principal). Falla con error explícito si falta algún archivo o binario esperado.
- **R6.** `npm/publish.mjs` recibe la carpeta preparada (`out/npm/`), publica primero los 6 paquetes de plataforma y por último `@unicornhub/unicorn` directamente con `--access public --provenance` (siempre como versión pública `latest`), y antes de cada `npm publish` consulta si esa versión exacta ya existe en el registry para omitirla sin fallar (reintento seguro). Soporta `--dry-run` para verificar el plan sin publicar.
- **R7.** [.github/workflows/release.yml](../../../.github/workflows/release.yml) corre `node --test npm/test/*.test.mjs` en `test` y agrega el job `publish-npm` (`needs: [package, release]`, `permissions: contents: read, id-token: write`) que descarga los artifacts de `package`, genera `SHA256SUMS.txt`, arma `out/npm/` con `npm/prepare.mjs` y publica con `npm/publish.mjs`. Si el secret `NPM_TOKEN` está definido lo usa para autenticar; si está vacío deja que npm use OIDC Trusted Publishing sin configurar un `_authToken` vacío.
- **R8.** [unicorn_build.ps1](../../../unicorn_build.ps1) y [unicorn_build.sh](../../../unicorn_build.sh) ejecutan `node --test npm/test/*.test.mjs` durante `--test` (cuando no se pasa `--core`).
- **R9.** `npm/test/` cubre con `node --test` (sin red ni estado real del usuario): mapeo y detección de plataformas, errores por plataforma/libc/paquete ausente, `--version`/`--help`/flags desconocidos, ejecución exitosa y propagación de código de salida con un binario falso, `prepare.mjs` completo sobre archivos `.zip` y `.tar.gz` sintéticos (incluyendo validación de `Cargo.toml`, `SHA256SUMS.txt`, permisos `0755` en Unix y metadatos `os`/`cpu`/`libc`/`bin`/`optionalDependencies`), y `publish.mjs` (orden de publicación, omisión de versiones ya publicadas y `--dry-run`).
- **R10.** [README.md](../../../README.md), [README.ES.md](../../../README.ES.md) y [.litespec/docs/instalador.md](../../docs/instalador.md) documentan la instalación con `npx @unicornhub/unicorn@latest`, los requisitos en Linux (glibc + GTK 4 / WebKitGTK 6.0) y la publicación automática en npm desde `release.yml` (`NPM_TOKEN` / Trusted Publishing).

## Decisiones y supuestos

- **Peso verificado del binario:** `out/unicorn-manager.exe` (Windows x64) pesa **188,2 MB** sin comprimir y **23,6 MB** comprimido con gzip (ratio ~8:1 por las tablas de tree-sitter), cómodamente dentro de los límites prácticos del registry de npm.
- **Nombre del binario en `"bin"` (`unicorn-manager`, no `unicorn`):** `npx @unicornhub/unicorn` ejecuta automáticamente la única entrada de `"bin"` aunque se llame `unicorn-manager`. Usar `"unicorn-manager"` evita que un usuario que corra por error `npm install -g @unicornhub/unicorn` pise en el `PATH` el comando `unicorn` (la CLI en Rust que invocan los hooks).
- **Ejecución síncrona (`spawnSync`):** evita que runners como `pnpx`/`bunx` limpien temporales antes de tiempo y muestra en consola errores de arranque en Linux (p. ej. falta de GTK 4 / WebKitGTK 6.0). Al completar la instalación y pulsar **Abrir administrador**, `OpenInstalled()` abre la copia instalada desacoplada y cierra la externa, terminando `npx` limpiamente.
- **Sin `postinstall` ni dependencias externas:** garantiza funcionamiento bajo `--ignore-scripts`, elimina riesgos de cadena de suministro y no requiere `npm ci` adicional.
- **Autenticación dual en CI (`NPM_TOKEN` y OIDC):** permite hacer la primera publicación (que crea los 7 paquetes en npm) con un Granular Access Token en el secret `NPM_TOKEN` y migrar después a npm Trusted Publishing (OIDC) simplemente borrando el secret, sin editar el workflow.
- **Linux `glibc`:** CI compila sobre `ubuntu-latest` y `ubuntu-24.04-arm`, por lo que los paquetes Linux llevan `"libc": ["glibc"]`. En musl/Alpine el lanzador informa el límite con claridad.
- **Sin duplicar versión en fuente:** `npm/` no hardcodea la versión de release; `npm/prepare.mjs` toma la versión del tag y la contrasta contra [Cargo.toml](../../../Cargo.toml), igual que `Resolve-Version` en [unicorn_build.ps1](../../../unicorn_build.ps1).
- **Publicación directa (sin flujo de pre-releases en npm):** el proyecto publica versiones continuas directo a release; cada release desde el actual sale en GitHub y en npm bajo `latest`. En los README se recomienda `npx @unicornhub/unicorn@latest` para que `npx` no reutilice una copia vieja en caché.

## Acuerdo

Confirmado por el usuario el 21/12/2026:
- Cuenta de npm `unicornhub` creada con 2FA activado.
- Paquete principal `@unicornhub/unicorn` (`npx @unicornhub/unicorn`) y paquetes por plataforma `@unicornhub/unicorn-<os>-<arch>`.
- Alcance inicial: **enfoque 1** (`npx` lanza Unicorn Manager actual, sin cambios en Rust ni Go).
- Versiones continuas directo a release (sin pre-releases): se publica todo directo en `latest` a partir del próximo release.
- **Autorizaciones:** implementación de los pasos 01 y 02 autorizada el 21/12/2026; cierre y archivado (`litespec-archive`) autorizados por el usuario el 21/12/2026.

## Pasos

| Paso | Archivo | Prerrequisitos | Cubre | Estado |
|---|---|---|---|---|
| 01 | [01-paquete-y-scripts-npm.md](01-paquete-y-scripts-npm.md) | ninguno | R1, R2, R3, R4, R5, R6, R9 | `done` |
| 02 | [02-ci-builds-y-docs.md](02-ci-builds-y-docs.md) | 01 | R7, R8, R10 | `done` |

## Verificación global y próximos pasos

- **Evidencia global (21/12/2026):**
  - `node --test npm/test`: **6/6 tests en verde** (Node v26.8.1, npm 12.0.2), incluyendo `npm pack --dry-run --json` sobre `@unicornhub/unicorn` y `@unicornhub/unicorn-win32-x64`.
  - Extractor ZIP en Node puro (`extractZipEntry`): verificado también contra `.zip` real generado por PowerShell `Compress-Archive`.
  - `unicorn_build.ps1`: parseo PowerShell OK, BOM UTF-8 (`EF BB BF`) intacto y `--help` verificado.
  - `unicorn_build.sh` y todos los archivos `npm/*.mjs`: fin de línea LF (`CRLF=False`) verificado (`bash -n` no disponible en Windows; cubierto en CI Linux/macOS).
  - `.github/workflows/release.yml`: YAML válido (`yaml.safe_load` OK); `publish-npm` depende de `[package, release]`, limpia `_authToken` vacío cuando no hay `NPM_TOKEN` y conserva `workflow_dispatch` sin inputs obligatorios.
  - No se tocaron archivos de Rust (`crates/`) ni de Go/Svelte (`installer/`).
- **Documentación viva actualizada:** [.litespec/docs/instalador.md](../../docs/instalador.md), [.litespec/docs/index.md](../../docs/index.md), [README.md](../../../README.md), [README.ES.md](../../../README.ES.md) y [AGENTS.md](../../../AGENTS.md).
- **Verificación real pendiente (usuario, en el próximo release):** cargar el secret `NPM_TOKEN` en GitHub Actions, disparar `gh workflow run release.yml --ref vX.Y.Z`, confirmar la publicación con provenance de los 7 paquetes en npmjs.com y probar `npx @unicornhub/unicorn@latest` (luego opcionalmente migrar a OIDC Trusted Publishing borrando `NPM_TOKEN`).
- **Cierre:** verificado y archivado en `.litespec/archived/2612211631-distribucion-npx/`.
