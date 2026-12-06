#Requires -Version 7.3
# Compila unicorn y Unicorn Manager. Todo lo que genera queda en out/ (no se versiona).
# Ayuda: ./unicorn_build.ps1 --help. Su par para Linux y macOS es unicorn_build.sh.

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

$help = @'
Uso: ./unicorn_build.ps1 [opciones]

Sin opciones compila unicorn (núcleo, release) y Unicorn Manager, que lo
embebe. Todo queda en out/ (ignorado por git):
  out/unicorn[.exe]           el núcleo (CLI)
  out/unicorn-manager[.exe]   el instalador y administrador gráfico

Opciones (se pueden combinar):
  --core            Solo el núcleo: sin frontend ni Unicorn Manager.
  --test            Antes de compilar corre las verificaciones; si alguna
                    falla, no compila nada. Con --core, solo las de Rust
                    (fmt, clippy, test); sin --core, también las del
                    frontend (svelte-check) y las de Go (gofmt, vet, test).
  --clean           Compilación limpia: borra out/, target/release y lo
                    intermedio del instalador (payload y frontend/dist)
                    antes de empezar, y lo intermedio otra vez al terminar.
                    No toca target/debug ni node_modules.
  --bench           Al terminar mide la recuperación con el binario nuevo
                    (unicorn admin eval sobre tests/fixtures, sin índice y
                    con UNICORN_STATS=0). Tarda segundos.
  --package         Crea además el paquete de distribución
                    unicorn-<versión>-<os>-<arch>.zip|tar.gz y su .sha256.
                    No se combina con --core.
  --version vX.Y.Z  Versión que se graba en Unicorn Manager (por defecto
                    "dev"). Tiene que coincidir con la de Cargo.toml.
  --help            Esta ayuda.

Ejemplos:
  ./unicorn_build.ps1                    núcleo + manager, sin tests
  ./unicorn_build.ps1 --test             tests; si pasan, núcleo + manager
  ./unicorn_build.ps1 --core --test      tests de Rust y solo el núcleo
  ./unicorn_build.ps1 --clean            todo desde cero
  ./unicorn_build.ps1 --core --bench     núcleo y medición rápida
  ./unicorn_build.ps1 --version v0.5.2 --package   paquete de release
'@

# El flujo principal; PowerShell necesita las funciones definidas antes de llamarlas, por
# eso se invoca al final del archivo.
function Invoke-Build([string[]]$arguments) {
    $opt = Read-Options $arguments
    if ($opt.Help) { Write-Host $help; return }

    $repo = $PSScriptRoot
    $installer = Join-Path $repo 'installer'
    $frontend = Join-Path $installer 'frontend'
    $payload = Join-Path $installer 'payload'
    $out = Join-Path $repo 'out'
    $exe = if ($IsWindows) { '.exe' } else { '' }
    $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $repo 'target' }
    $started = Get-Date

    Assert-Version $opt.Version
    if ($opt.Clean) { Remove-Previous }
    New-Item -ItemType Directory -Force -Path $out | Out-Null

    if ($opt.Test) { Test-Rust }
    Build-Core
    if (-not $opt.Core) {
        Build-Frontend
        if ($opt.Test) { Test-Go }
        Build-Manager
        if ($opt.Package) { New-Package }
    }
    if ($opt.Bench) { Measure-Core }
    if ($opt.Clean) { Remove-Intermediate }
    Show-Summary
}

# --- detalles ---

function Read-Options([string[]]$arguments) {
    # Flags al estilo GNU (--test) y también con un guion (-test), como los pasa PowerShell.
    $o = [ordered]@{ Core = $false; Test = $false; Clean = $false; Bench = $false; Package = $false; Help = $false; Version = 'dev' }
    for ($i = 0; $i -lt $arguments.Count; $i++) {
        switch -Regex ($arguments[$i]) {
            '^--?(h|help|\?)$' { $o.Help = $true }
            '^--?core$' { $o.Core = $true }
            '^--?test$' { $o.Test = $true }
            '^--?clean$' { $o.Clean = $true }
            '^--?bench$' { $o.Bench = $true }
            '^--?package$' { $o.Package = $true }
            '^--?version$' {
                $i++
                if ($i -ge $arguments.Count) { Stop-Build '--version necesita un valor (dev o vX.Y.Z).' }
                $o.Version = $arguments[$i]
            }
            default { Stop-Build "Opción desconocida: $_ (ver --help)." }
        }
    }
    if ($o.Core -and $o.Package) { Stop-Build '--package necesita Unicorn Manager: no se combina con --core.' }
    $o
}

function Stop-Build([string]$message) {
    Write-Host "ERROR: $message" -ForegroundColor Red
    exit 1
}

function Step([string]$title) {
    Write-Host "`n==> $title" -ForegroundColor Cyan
}

# El tag vX.Y.Z tiene que coincidir con la versión del workspace de Cargo.
function Assert-Version([string]$version) {
    if ($version -notmatch '^(dev|v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?)$') {
        Stop-Build "Versión inválida: $version (dev o vX.Y.Z)."
    }
    if ($version -eq 'dev') { return }
    $cargo = (Select-String -LiteralPath (Join-Path $repo 'Cargo.toml') -Pattern '^version\s*=\s*"([^"]+)"').Matches[0].Groups[1].Value
    if ($version -notmatch "^v$([regex]::Escape($cargo))(-|$)") {
        Stop-Build "La versión $version no coincide con la de Cargo.toml ($cargo)."
    }
}

function Remove-Previous {
    Step 'limpieza previa'
    cargo clean --release --manifest-path (Join-Path $repo 'Cargo.toml') --target-dir $target
    Remove-Item -LiteralPath $out -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Intermediate
}

# Lo que el instalador necesita solo mientras compila. payload/README.md sí se versiona.
function Remove-Intermediate {
    Get-ChildItem -LiteralPath $payload -File | Where-Object Name -ne 'README.md' | Remove-Item -Force
    Remove-Item -LiteralPath (Join-Path $frontend 'dist') -Recurse -Force -ErrorAction SilentlyContinue
}

function Test-Rust {
    Step 'verificaciones de Rust (fmt, clippy, test)'
    Push-Location $repo
    try {
        cargo fmt --all --check
        cargo clippy --workspace --all-targets --locked -- -D warnings
        cargo test --workspace --locked
    } finally { Pop-Location }
}

function Build-Core {
    Step 'unicorn (release)'
    cargo build --release --locked -p unicorn-cli --manifest-path (Join-Path $repo 'Cargo.toml') --target-dir $target
    Copy-Item -LiteralPath (Join-Path $target "release/unicorn$exe") -Destination $out -Force
}

function Build-Frontend {
    Step 'payload y frontend'
    Copy-Item -LiteralPath (Join-Path $out "unicorn$exe") -Destination $payload -Force
    Copy-Item -LiteralPath (Join-Path $repo 'skills/unicorn/SKILL.md') -Destination $payload -Force
    Push-Location $frontend
    try {
        # npm ci solo si faltan las dependencias o cambió el lock: tarda y casi nunca hace falta.
        $installed = Join-Path $frontend 'node_modules/.package-lock.json'
        $lock = Join-Path $frontend 'package-lock.json'
        if (-not (Test-Path $installed) -or (Get-Item $lock).LastWriteTime -gt (Get-Item $installed).LastWriteTime) {
            npm ci --no-audit --no-fund
        }
        if ($opt.Test) { npm run check }
        npm run build
    } finally { Pop-Location }
}

# Después del frontend: el manager embebe frontend/dist y sin él no compila.
function Test-Go {
    Step 'verificaciones de Go (gofmt, vet, test)'
    Push-Location $installer
    try {
        $unformatted = gofmt -l .
        if ($unformatted) { Stop-Build "gofmt: sin formato:`n$($unformatted -join "`n")" }
        go vet ./...
        go test ./...
    } finally { Pop-Location }
}

function Build-Manager {
    Step "unicorn-manager $($opt.Version)"
    $ldflags = "-s -w -X main.version=$($opt.Version)"
    if ($IsWindows) { $ldflags += ' -H windowsgui' }
    Push-Location $installer
    try {
        go build -trimpath -buildvcs=false -ldflags $ldflags -o (Join-Path $out "unicorn-manager$exe") .
    } finally { Pop-Location }
}

function New-Package {
    Step 'paquete'
    $os = if ($IsWindows) { 'windows' } elseif ($IsMacOS) { 'darwin' } else { 'linux' }
    $arch = switch ([System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture) {
        'X64' { 'amd64' }
        'Arm64' { 'arm64' }
        default { Stop-Build "Arquitectura no soportada: $_" }
    }
    $name = "unicorn-$($opt.Version)-$os-$arch"
    $manager = "unicorn-manager$exe"
    $docs = 'LICENSE', 'README.md', 'README.ES.md'
    if ($IsWindows) {
        $archive = Join-Path $out "$name.zip"
        $files = @(Join-Path $out $manager) + ($docs | ForEach-Object { Join-Path $repo $_ })
        Compress-Archive -LiteralPath $files -DestinationPath $archive -Force
    } else {
        $archive = Join-Path $out "$name.tar.gz"
        tar -czf $archive -C $out $manager -C $repo @docs
    }
    $hash = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
    [System.IO.File]::WriteAllText("$archive.sha256", "$hash  $(Split-Path -Leaf $archive)`n")
}

# Medición barata con el binario recién compilado: no usa índice ni registra estadísticas.
function Measure-Core {
    Step 'medición (admin eval, tests/fixtures/basic-queries.json)'
    $env:UNICORN_STATS = '0'
    try {
        & (Join-Path $out "unicorn$exe") admin eval (Join-Path $repo 'tests/fixtures/basic-queries.json') --no-index
    } finally { Remove-Item Env:UNICORN_STATS }
}

function Show-Summary {
    $elapsed = (Get-Date) - $started
    Step ("listo en {0:mm\:ss} -> {1}" -f $elapsed, $out)
    Get-ChildItem -LiteralPath $out -File | ForEach-Object {
        Write-Host ("  {0,-44} {1,8:N1} MB" -f $_.Name, ($_.Length / 1MB))
    }
}

Invoke-Build $args
