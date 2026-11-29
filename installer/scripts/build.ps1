#Requires -Version 7.3
<#
.SYNOPSIS
    Compila el instalador de Unicorn para el sistema actual.

.DESCRIPTION
    1. Compila unicorn completo (`--features embeddings`) en release.
    2. Copia el binario y la plantilla de la skill a installer/payload/.
    3. Compila installer/dist/unicorn-installer[.exe] con la versión indicada.
    4. Con -Package, genera además el paquete de distribución
       unicorn-<versión>-<os>-<arch>.zip|tar.gz y su .sha256.

    La compilación nativa de llama.cpp necesita un compilador C/C++, CMake y
    libclang. Si `cmake` no está en el PATH o falta LIBCLANG_PATH, pásalos con
    -CMakeDir y -LibClangPath.
#>
[CmdletBinding()]
param(
    [ValidatePattern('^(dev|v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?)$')]
    [string]$Version = 'dev',
    [switch]$Package,
    [string]$CMakeDir,
    [string]$LibClangPath,
    # Carpeta de compilación de cargo; reutilizar una existente evita recompilar llama.cpp.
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

if ($CMakeDir) { $env:PATH = "$CMakeDir$([IO.Path]::PathSeparator)$env:PATH" }
if ($LibClangPath) { $env:LIBCLANG_PATH = $LibClangPath }
if (-not (Get-Command cmake -ErrorAction SilentlyContinue)) {
    throw 'No se encontró cmake. Agrégalo al PATH o usa -CMakeDir.'
}
if (-not $env:LIBCLANG_PATH -and $IsWindows) {
    throw 'Falta LIBCLANG_PATH (carpeta de libclang.dll). Defínelo o usa -LibClangPath.'
}

Write-Host '==> unicorn (release, --features embeddings)'
cargo build --release --locked -p unicorn-cli --features embeddings --manifest-path (Join-Path $repo 'Cargo.toml') --target-dir $target

Write-Host '==> payload'
Copy-Item -LiteralPath (Join-Path $target "release/unicorn$exe") -Destination $payload -Force
Copy-Item -LiteralPath (Join-Path $repo 'skills/unicorn/SKILL.md') -Destination $payload -Force

Write-Host "==> instalador $Version"
New-Item -ItemType Directory -Force -Path $output | Out-Null
$binary = Join-Path $output "unicorn-installer$exe"
Push-Location $installer
try {
    go build -trimpath -buildvcs=false -ldflags "-s -w -X main.version=$Version" -o $binary .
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
