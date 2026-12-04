#Requires -Version 7.3
<#
.SYNOPSIS
    Compila Unicorn Manager (instalador y administrador gráfico) para el sistema actual.

.DESCRIPTION
    1. Compila unicorn en release (Rust puro: sin compilador C/C++ ni CMake).
    2. Copia el binario y la plantilla de la skill a installer/payload/.
    3. Compila el frontend (installer/frontend: npm ci y npm run build). No hace falta el CLI
       wails3: los bindings TS están versionados en frontend/bindings.
    4. Compila installer/dist/unicorn-manager[.exe] con la versión indicada (en Windows, como
       aplicación gráfica, sin consola).
    5. Con -Package, genera además el paquete de distribución
       unicorn-<versión>-<os>-<arch>.zip|tar.gz y su .sha256.
#>
[CmdletBinding()]
param(
    [ValidatePattern('^(dev|v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?)$')]
    [string]$Version = 'dev',
    [switch]$Package,
    # Carpeta de compilación de cargo.
    [string]$TargetDir,
    [string]$OutputDirectory = (Join-Path $PSScriptRoot '../dist')
)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

$installer = Split-Path -Parent $PSScriptRoot
$repo = Split-Path -Parent $installer
$payload = Join-Path $installer 'payload'
$exe = if ($IsWindows) { '.exe' } else { '' }
$target = if ($TargetDir) {
    $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($TargetDir)
} else {
    Join-Path $repo 'target'
}
$output = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputDirectory)

# El tag vX.Y.Z tiene que coincidir con la versión del workspace de Cargo.
if ($Version -ne 'dev') {
    $cargoVersion = (Select-String -LiteralPath (Join-Path $repo 'Cargo.toml') -Pattern '^version\s*=\s*"([^"]+)"').Matches[0].Groups[1].Value
    if ($Version -notmatch "^v$([regex]::Escape($cargoVersion))(-|$)") {
        throw "La versión $Version no coincide con la de Cargo.toml ($cargoVersion)."
    }
}

Write-Host '==> unicorn (release)'
cargo build --release --locked -p unicorn-cli --manifest-path (Join-Path $repo 'Cargo.toml') --target-dir $target

Write-Host '==> payload'
Copy-Item -LiteralPath (Join-Path $target "release/unicorn$exe") -Destination $payload -Force
Copy-Item -LiteralPath (Join-Path $repo 'skills/unicorn/SKILL.md') -Destination $payload -Force

Write-Host '==> frontend'
Push-Location (Join-Path $installer 'frontend')
try {
    npm ci --no-audit --no-fund
    npm run build
} finally {
    Pop-Location
}

Write-Host "==> unicorn-manager $Version"
New-Item -ItemType Directory -Force -Path $output | Out-Null
$binary = Join-Path $output "unicorn-manager$exe"
$ldflags = "-s -w -X main.version=$Version"
if ($IsWindows) { $ldflags += ' -H windowsgui' }
Push-Location $installer
try {
    go build -trimpath -buildvcs=false -ldflags $ldflags -o $binary .
} finally {
    Pop-Location
}
Write-Host "Listo: $binary"

if (-not $Package) { return }

$os = if ($IsWindows) { 'windows' } elseif ($IsMacOS) { 'darwin' } else { 'linux' }
$arch = switch ([System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture) {
    'X64' { 'amd64' }
    'Arm64' { 'arm64' }
    default { throw "Arquitectura no soportada: $_" }
}
$name = "unicorn-$Version-$os-$arch"
$contents = @($binary) + @(Get-ChildItem -LiteralPath $repo -File | Where-Object Name -In 'LICENSE', 'README.md', 'README.ES.md' | ForEach-Object FullName)
if ($IsWindows) {
    $archive = Join-Path $output "$name.zip"
    Compress-Archive -LiteralPath $contents -DestinationPath $archive -Force
} else {
    $archive = Join-Path $output "$name.tar.gz"
    $readmes = $contents | Where-Object { $_ -ne $binary } | ForEach-Object { Split-Path -Leaf $_ }
    tar -czf $archive -C $output (Split-Path -Leaf $binary) -C $repo @readmes
}
$hash = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
[System.IO.File]::WriteAllText("$archive.sha256", "$hash  $(Split-Path -Leaf $archive)`n")
Write-Host "Paquete: $archive"
