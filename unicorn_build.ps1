# Compila unicorn y Unicorn Manager. Todo lo que genera queda en out/ (no se versiona).
# Ayuda: .\unicorn_build.ps1 --help. Su par para Linux y macOS es unicorn_build.sh.
# Corre en Windows PowerShell 5.1 (el que trae Windows) y en PowerShell 7 (pwsh, también en
# Linux y macOS, como en CI). Se guarda con BOM: sin él, 5.1 lee los acentos como ANSI.

$ErrorActionPreference = 'Stop'

$help = @'
Uso: .\unicorn_build.ps1 [opciones]

Sin opciones compila unicorn (núcleo, release) y Unicorn Manager, que lo
embebe. Todo queda en out/ (ignorado por git):
  out/unicorn[.exe]           el núcleo (CLI)
  out/unicorn-manager[.exe]   el instalador y administrador gráfico

Opciones (se pueden combinar):
  --core            Solo el núcleo: sin frontend ni Unicorn Manager.
  --test            Antes de compilar corre las verificaciones; si alguna
                    falla, no compila nada. Con --core, solo las de Rust
                    (fmt, clippy, test); sin --core, también las del
                    frontend (svelte-check, test), Go (gofmt, vet, test)
                    y npm (node --test).
  --clean           Compilación limpia: borra out/, target/release y lo
                    intermedio del backend (payload, dist y .syso)
                    antes de empezar, y lo intermedio otra vez al terminar.
                    No toca target/debug ni node_modules.
  --purge           Al terminar borra target/ entero (cargo clean): quedan
                    solo los binarios de out/. La próxima compilación
                    arranca de cero (~2 min). Sin --purge, el script avisa
                    si target/ pasa de 10 GB.
  --bench           Al terminar mide la recuperación con el binario nuevo
                    (unicorn admin eval sobre tests/fixtures, sin índice y
                    con UNICORN_STATS=0). Tarda segundos.
  --package         Crea además el paquete de distribución
                    unicorn-<versión>-<os>-<arch>.zip|tar.gz y su .sha256.
                    No se combina con --core.
  --version vX.Y.Z  Versión que se graba en Unicorn Manager (por defecto
                    la de Cargo.toml). Tiene que coincidir con ella.
  --help            Esta ayuda.

Diagnóstico (solo para probar; ninguna se combina con --package, y sin
--core Unicorn Manager embebe ese núcleo):
  --debug           Todo el diagnóstico: hoy, lo mismo que --dev-log.
  --dev-log         Registro de eventos en ~/.unicorn/logs/dev.jsonl (rota a
                    los 5 MB y nunca borra). Guarda comandos y entradas
                    completas. unicorn --version termina en +dev-log.
  Ver .litespec/docs/benchmarks.md (Features de compilación para medir).

Necesita en el PATH: cargo (Rust, rustup.rs); sin --core, además go (1.26+)
y npm (Node.js 24+). Si Windows dice que la ejecución de scripts está
deshabilitada, una vez por usuario:
  Set-ExecutionPolicy -Scope CurrentUser RemoteSigned
o para una sola corrida:
  powershell -ExecutionPolicy Bypass -File .\unicorn_build.ps1

Ejemplos:
  .\unicorn_build.ps1                    núcleo + manager, sin tests
  .\unicorn_build.ps1 --test             tests; si pasan, núcleo + manager
  .\unicorn_build.ps1 --core --test      tests de Rust y solo el núcleo
  .\unicorn_build.ps1 --clean            todo desde cero
  .\unicorn_build.ps1 --purge            compila y deja solo out/
  .\unicorn_build.ps1 --core --bench     núcleo y medición rápida
  .\unicorn_build.ps1 --core --debug     núcleo con registro de diagnóstico
  .\unicorn_build.ps1 --version v0.5.21 --package   paquete de release
'@

# El flujo principal; PowerShell necesita las funciones definidas antes de llamarlas, por
# eso se invoca al final del archivo.
function Invoke-Build([string[]]$arguments) {
    $opt = Read-Options $arguments
    if ($opt.Help) { Write-Host $help; return }

    $repo = $PSScriptRoot
    $installer = Join-Path $repo 'installer'
    $frontend = Join-Path $installer 'frontend'
    $backend = Join-Path $installer 'backend'
    $payload = Join-Path $backend 'payload'
    # Única fuente del logo: ícono del ejecutable, del acceso directo y de la interfaz.
    $logo = Join-Path $repo 'assets/unicorn.logo.png'
    $out = Join-Path $repo 'out'
    # $IsWindows no existe en 5.1, que solo corre en Windows.
    $onWindows = $IsWindows -or $PSVersionTable.PSEdition -eq 'Desktop'
    $exe = if ($onWindows) { '.exe' } else { '' }
    $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $repo 'target' }
    $started = Get-Date

    $opt.Version = Resolve-Version $opt.Version
    Assert-Tools
    if ($opt.Clean) { Remove-Previous }
    New-Item -ItemType Directory -Force -Path $out | Out-Null

    if ($opt.Test) { Test-Rust }
    Build-Core
    if (-not $opt.Core) {
        Build-Frontend
        if ($opt.Test) {
            Test-Go
            Test-Npm
        }
        Build-Manager
        if ($opt.Package) { New-Package }
    }
    if ($opt.Bench) { Measure-Core }
    if ($opt.Clean) { Remove-Intermediate }
    if ($opt.Purge) { Remove-Target } else { Assert-TargetSize }
    Show-Summary
}

# --- detalles ---

function Read-Options([string[]]$arguments) {
    # Flags al estilo GNU (--test) y también con un guion (-test), como los pasa PowerShell.
    $o = [ordered]@{ Core = $false; Test = $false; Clean = $false; Purge = $false; Bench = $false; Package = $false; DevLog = $false; Help = $false; Version = '' }
    for ($i = 0; $i -lt $arguments.Count; $i++) {
        switch -Regex ($arguments[$i]) {
            '^--?(h|help|\?)$' { $o.Help = $true }
            '^--?core$' { $o.Core = $true }
            '^--?test$' { $o.Test = $true }
            '^--?clean$' { $o.Clean = $true }
            '^--?purge$' { $o.Purge = $true }
            '^--?bench$' { $o.Bench = $true }
            '^--?package$' { $o.Package = $true }
            '^--?(debug|dev-log)$' { $o.DevLog = $true }
            '^--?version$' {
                $i++
                if ($i -ge $arguments.Count) { Stop-Build '--version necesita un valor (vX.Y.Z).' }
                $o.Version = $arguments[$i]
            }
            default { Stop-Build "Opción desconocida: $_ (ver --help)." }
        }
    }
    if ($o.Core -and $o.Package) { Stop-Build '--package necesita Unicorn Manager: no se combina con --core.' }
    if ($o.Package -and $o.DevLog) {
        Stop-Build '--package es una release: no se combina con --debug ni --dev-log.'
    }
    $o.Features = @(Get-Features $o)
    $o
}

# Las features de diagnóstico de unicorn-cli que pidieron los flags.
function Get-Features($o) {
    if ($o.DevLog) { 'dev-log' }
}

function Stop-Build([string]$message) {
    Write-Host "ERROR: $message" -ForegroundColor Red
    exit 1
}

function Step([string]$title) {
    Write-Host "`n==> $title" -ForegroundColor Cyan
}

# Corre un programa externo y corta si falla. 5.1 no tiene $PSNativeCommandUseErrorActionPreference,
# y con 'Stop' convertiría en error cualquier línea que cargo o npm escriban en stderr.
function Invoke-Tool {
    $tool, $rest = $args
    $ErrorActionPreference = 'Continue'
    & $tool @rest
    if ($LASTEXITCODE -ne 0) { Stop-Build "falló: $tool $rest (código $LASTEXITCODE)" }
}

# El tag vX.Y.Z tiene que coincidir con la versión del workspace de Cargo.
function Resolve-Version([string]$version) {
    $cargo = (Select-String -LiteralPath (Join-Path $repo 'Cargo.toml') -Pattern '^version\s*=\s*"([^"]+)"').Matches[0].Groups[1].Value
    # Sin --version, el Manager lleva la versión del workspace: así se ve cuál está instalado.
    if (-not $version) { return "v$cargo" }
    if ($version -notmatch '^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$') {
        Stop-Build "Versión inválida: $version (vX.Y.Z)."
    }
    if ($version -notmatch "^v$([regex]::Escape($cargo))(-|$)") {
        Stop-Build "La versión $version no coincide con la de Cargo.toml ($cargo)."
    }
    return $version
}

# Antes de compilar nada: qué falta y dónde se consigue.
function Assert-Tools {
    $needed = [ordered]@{ cargo = 'Rust: https://rustup.rs' }
    if (-not $opt.Core) {
        $needed.go = 'Go 1.26+: https://go.dev/dl (winget install GoLang.Go)'
        $needed.npm = 'Node.js 24+: https://nodejs.org (winget install OpenJS.NodeJS)'
    }
    $missing = @($needed.Keys | Where-Object { -not (Get-Command $_ -ErrorAction SilentlyContinue) })
    if ($missing) {
        Stop-Build ("faltan herramientas en el PATH:`n" + (($missing | ForEach-Object { "  $_ -> $($needed[$_])" }) -join "`n"))
    }
}

function Remove-Previous {
    Step 'limpieza previa'
    Invoke-Tool cargo clean --release --manifest-path (Join-Path $repo 'Cargo.toml') --target-dir $target
    Remove-Item -LiteralPath $out -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Intermediate
}

# Lo que el instalador necesita solo mientras compila. payload/README.md sí se versiona.
function Remove-Intermediate {
    Get-ChildItem -LiteralPath $payload -File | Where-Object Name -ne 'README.md' | Remove-Item -Force
    Get-ChildItem -LiteralPath $backend -Filter 'rsrc_windows_*.syso' | Remove-Item -Force
    Remove-Item -LiteralPath (Join-Path $backend 'dist') -Recurse -Force -ErrorAction SilentlyContinue
}

# cargo nunca poda target/: cada cambio de código, feature o versión de Rust deja otra copia.
function Remove-Target {
    Step 'purga de target/ (cargo clean)'
    Invoke-Tool cargo clean --manifest-path (Join-Path $repo 'Cargo.toml') --target-dir $target
}

# Es solo un aviso, después de una compilación que ya salió bien: si no se puede medir (otro
# cargo borra archivos de target/ mientras se recorre), no avisa y el script sigue.
function Assert-TargetSize {
    if (-not (Test-Path -LiteralPath $target)) { return }
    $size = 0
    try {
        # La enumeración ya trae el tamaño de cada archivo: no se vuelve a leer del disco.
        foreach ($file in ([System.IO.DirectoryInfo]$target).EnumerateFiles('*', 'AllDirectories')) {
            $size += $file.Length
        }
    } catch { return }
    if ($size -gt 10GB) {
        Write-Host ("`nAVISO: target/ ocupa {0:N1} GB. Para liberarlo: .\unicorn_build.ps1 --purge" -f ($size / 1GB)) -ForegroundColor Yellow
    }
}

# Clippy y los tests corren dos veces: sin features y con todas las de diagnóstico, así el código
# que solo existe con ellas no se rompe sin que nadie lo note. No dependen de los flags.
function Test-Rust {
    Step 'verificaciones de Rust (fmt, clippy, test; sin y con diagnóstico)'
    $diagnostic = 'unicorn-cli/dev-log'
    Push-Location $repo
    try {
        Invoke-Tool cargo fmt --all --check
        # '--' entre comillas: sin ellas PowerShell se lo queda y no llega a cargo.
        Invoke-Tool cargo clippy --workspace --all-targets --locked '--' -D warnings
        Invoke-Tool cargo clippy --workspace --all-targets --locked --features $diagnostic '--' -D warnings
        Invoke-Tool cargo test --workspace --locked
        Invoke-Tool cargo test --workspace --locked --features $diagnostic
    } finally { Pop-Location }
}

function Build-Core {
    $features = @()
    if ($opt.Features) { $features = '--features', ($opt.Features -join ',') }
    Step ('unicorn (release{0})' -f (($opt.Features | ForEach-Object { " + $_" }) -join ''))
    Invoke-Tool cargo build --release --locked -p unicorn-cli @features --manifest-path (Join-Path $repo 'Cargo.toml') --target-dir $target
    Copy-Item -LiteralPath (Join-Path $target "release/unicorn$exe") -Destination $out -Force
}

function Build-Frontend {
    Step 'payload y frontend'
    Copy-Item -LiteralPath (Join-Path $out "unicorn$exe") -Destination $payload -Force
    Copy-Item -LiteralPath (Join-Path $repo 'skills/unicorn/SKILL.md') -Destination $payload -Force
    # El logo es el ícono del acceso directo de Linux; la interfaz lo importa de assets/.
    Copy-Item -LiteralPath $logo -Destination (Join-Path $payload 'unicorn.png') -Force
    Push-Location $frontend
    try {
        # npm ci solo si faltan las dependencias o cambió el lock: tarda y casi nunca hace falta.
        $installed = Join-Path $frontend 'node_modules/.package-lock.json'
        $lock = Join-Path $frontend 'package-lock.json'
        if (-not (Test-Path $installed) -or (Get-Item $lock).LastWriteTime -gt (Get-Item $installed).LastWriteTime) {
            Invoke-Tool npm ci --no-audit --no-fund
        }
        if ($opt.Test) {
            Invoke-Tool npm run check
            Invoke-Tool npm test
        }
        Invoke-Tool npm run build
    } finally { Pop-Location }
}

# Después del frontend: el Manager embebe backend/dist y sin él no compila.
function Test-Go {
    Step 'verificaciones de Go (gofmt, vet, test)'
    Push-Location $backend
    try {
        $unformatted = gofmt -l .
        if ($LASTEXITCODE -ne 0) { Stop-Build 'falló: gofmt -l .' }
        if ($unformatted) { Stop-Build "gofmt: sin formato:`n$($unformatted -join "`n")" }
        Invoke-Tool go vet ./...
        Invoke-Tool go test ./...
    } finally { Pop-Location }
}

function Test-Npm {
    Step 'verificaciones del paquete npm (node --test)'
    Push-Location $repo
    try {
        Invoke-Tool node --test 'npm/test/*.test.mjs'
    } finally { Pop-Location }
}

function Build-Manager {
    Step "unicorn-manager $($opt.Version)"
    $ldflags = "-s -w -X main.version=$($opt.Version)"
    if ($onWindows) { $ldflags += ' -H windowsgui' }
    Push-Location $backend
    try {
        # El ícono del .exe sale del logo en cada compilación: cambiar el PNG alcanza.
        if ($onWindows) { Invoke-Tool go run ./cmd/syso $logo }
        Invoke-Tool go build -trimpath -buildvcs=false -ldflags $ldflags -o (Join-Path $out "unicorn-manager$exe") .
    } finally { Pop-Location }
}

function New-Package {
    Step 'paquete'
    $os = if ($onWindows) { 'windows' } elseif ($IsMacOS) { 'darwin' } else { 'linux' }
    $arch = switch ([System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture) {
        'X64' { 'amd64' }
        'Arm64' { 'arm64' }
        default { Stop-Build "Arquitectura no soportada: $_" }
    }
    $name = "unicorn-$($opt.Version)-$os-$arch"
    $manager = "unicorn-manager$exe"
    $docs = 'LICENSE', 'README.md', 'README.ES.md'
    if ($onWindows) {
        $archive = Join-Path $out "$name.zip"
        $files = @(Join-Path $out $manager) + ($docs | ForEach-Object { Join-Path $repo $_ })
        Compress-Archive -LiteralPath $files -DestinationPath $archive -Force
    } else {
        $archive = Join-Path $out "$name.tar.gz"
        Invoke-Tool tar -czf $archive -C $out $manager -C $repo @docs
    }
    $hash = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
    [System.IO.File]::WriteAllText("$archive.sha256", "$hash  $(Split-Path -Leaf $archive)`n")
}

# Medición barata con el binario recién compilado: no usa índice ni registra estadísticas.
function Measure-Core {
    Step 'medición (admin eval, tests/fixtures/basic-queries.json)'
    $env:UNICORN_STATS = '0'
    try {
        Invoke-Tool (Join-Path $out "unicorn$exe") admin eval (Join-Path $repo 'tests/fixtures/basic-queries.json') --no-index
    } finally { Remove-Item Env:UNICORN_STATS }
}

function Show-Summary {
    $elapsed = (Get-Date) - $started
    Step ("listo en {0:mm\:ss} -> {1}" -f $elapsed, $out)
    Get-ChildItem -LiteralPath $out -File | ForEach-Object {
        Write-Host ("  {0,-44} {1,8:N1} MB" -f $_.Name, ($_.Length / 1MB))
    }
    if ($opt.Features) {
        $embedded = if ($opt.Core) { '' } else { ' Unicorn Manager lo embebe.' }
        Write-Host ("`nAVISO: binario de diagnóstico ({0}): no distribuir.{1}" -f ($opt.Features -join ', '), $embedded) -ForegroundColor Yellow
    }
}

Invoke-Build $args
