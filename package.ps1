#!/usr/bin/env pwsh
$ErrorActionPreference = "Stop"

$workspace = $PSScriptRoot
$distDir = Join-Path $workspace "dist"
$packageDir = Join-Path $distDir "package"

if ([System.Runtime.InteropServices.RuntimeInformation]::IsOSPlatform([System.Runtime.InteropServices.OSPlatform]::Windows)) {
    $platform = "windows-x86_64"
    $binaryName = "orbis.exe"
} elseif ([System.Runtime.InteropServices.RuntimeInformation]::IsOSPlatform([System.Runtime.InteropServices.OSPlatform]::Linux)) {
    $platform = "linux-x86_64"
    $binaryName = "orbis"
} elseif ([System.Runtime.InteropServices.RuntimeInformation]::IsOSPlatform([System.Runtime.InteropServices.OSPlatform]::OSX)) {
    $platform = "macos"
    $binaryName = "orbis"
} else {
    throw "Unsupported operating system."
}

$targetBinary = Join-Path $workspace "target/release/$binaryName"
$archiveName = "orbis-$platform.tar.gz"
$archivePath = Join-Path $distDir $archiveName

Write-Host "Building Orbis (release)..."
Push-Location $workspace
try {
    cargo build --locked --release -p orbis
    if ($LASTEXITCODE -ne 0) {
        throw "Cargo build failed with exit code $LASTEXITCODE."
    }
} finally {
    Pop-Location
}

$requiredPaths = @(
    $targetBinary,
    (Join-Path $workspace "assets"),
    (Join-Path $workspace "LICENSE-MIT.txt"),
    (Join-Path $workspace "README.md")
)

foreach ($path in $requiredPaths) {
    if (-not (Test-Path $path)) {
        throw "Required release input not found: $path"
    }
}

if (Test-Path $packageDir) {
    Remove-Item $packageDir -Recurse -Force
}
New-Item -ItemType Directory -Path $packageDir -Force | Out-Null
New-Item -ItemType Directory -Path $distDir -Force | Out-Null

Copy-Item $targetBinary $packageDir
Copy-Item (Join-Path $workspace "assets") $packageDir -Recurse
Copy-Item (Join-Path $workspace "LICENSE-MIT.txt") $packageDir
Copy-Item (Join-Path $workspace "README.md") $packageDir

if (Test-Path $archivePath) {
    Remove-Item $archivePath -Force
}

Write-Host "Creating $archiveName..."
& tar -czf $archivePath -C $packageDir .
if ($LASTEXITCODE -ne 0) {
    throw "Failed to create release archive (tar exit code $LASTEXITCODE)."
}

$hash = (Get-FileHash -Path $archivePath -Algorithm SHA256).Hash.ToLowerInvariant()
"$hash  $archiveName" | Set-Content -Path (Join-Path $distDir "SHA256SUMS") -Encoding ascii

Write-Host ""
Write-Host "Distribution package created:"
Write-Host "  $archivePath"
Write-Host "  $(Join-Path $distDir 'SHA256SUMS')"
