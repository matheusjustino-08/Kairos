#!/usr/bin/env pwsh
Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$Root = Resolve-Path (Join-Path $PSScriptRoot "..")
Push-Location $Root
try {
    Write-Host "[KAIROS] Building release binaries (kairos-app & import-fighter)..."
    cargo build -j 2 --release -p kairos-app
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    cargo build -j 2 --release -p kairos-mod --bin import-fighter
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    $DistRoot = Join-Path $Root "dist"
    $BundleDir = Join-Path $DistRoot "kairos-v0.1-windows"
    $ZipPath = Join-Path $DistRoot "kairos-v0.1-windows.zip"

    if (Test-Path $BundleDir) {
        Remove-Item -Recurse -Force $BundleDir
    }
    New-Item -ItemType Directory -Force -Path $BundleDir | Out-Null

    Copy-Item (Join-Path $Root "target\release\kairos-app.exe") (Join-Path $BundleDir "kairos-app.exe")
    Copy-Item (Join-Path $Root "target\release\import-fighter.exe") (Join-Path $BundleDir "import-fighter.exe")

    New-Item -ItemType Directory -Force -Path (Join-Path $BundleDir "mods") | Out-Null
    Copy-Item -Recurse -Force (Join-Path $Root "mods\base") (Join-Path $BundleDir "mods\base")
    Copy-Item -Recurse -Force (Join-Path $Root "mods\template") (Join-Path $BundleDir "mods\template")
    Copy-Item -Recurse -Force (Join-Path $Root "locales") (Join-Path $BundleDir "locales")
    Copy-Item (Join-Path $Root "README.md") (Join-Path $BundleDir "README.md")
    Copy-Item (Join-Path $Root "mods\base\CREDITS.md") (Join-Path $BundleDir "CREDITS.md")

    if (Test-Path $ZipPath) {
        Remove-Item -Force $ZipPath
    }
    Compress-Archive -Path $BundleDir -DestinationPath $ZipPath -Force

    $ZipInfo = Get-Item $ZipPath
    $SizeMB = [Math]::Round($ZipInfo.Length / 1MB, 2)
    Write-Host "[OK] Packaged $ZipPath ($SizeMB MB)"
} finally {
    Pop-Location
}
