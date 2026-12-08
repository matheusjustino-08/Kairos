#!/usr/bin/env pwsh
param(
    [string]$Tag = ""
)
Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($Tag)) {
    if (-not [string]::IsNullOrWhiteSpace($env:RELEASE_TAG)) {
        $Tag = $env:RELEASE_TAG.Trim()
    } elseif (-not [string]::IsNullOrWhiteSpace($env:GITHUB_REF_NAME) -and $env:GITHUB_REF_NAME.StartsWith("v")) {
        $Tag = $env:GITHUB_REF_NAME.Trim()
    } else {
        $Tag = "v1.0.5"
    }
}
if (-not $Tag.StartsWith("v")) {
    $Tag = "v$Tag"
}

$Root = Resolve-Path (Join-Path $PSScriptRoot "..")
Push-Location $Root
try {
    Write-Host "[KAIROS] Building $Tag release binaries (kairos-app, kairos-signal, import-fighter, validate-mod, kairos-launcher)..."
    cargo build -j 2 --release -p kairos-app -p kairos-signal
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    cargo build -j 2 --release -p kairos-mod --bin import-fighter --bin validate-mod
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    if (-not (Test-Path (Join-Path $Root "launcher\dist"))) {
        npm --prefix launcher run build
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }
    cargo build -j 2 --release --manifest-path launcher\src-tauri\Cargo.toml
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    $DistRoot = Join-Path $Root "dist"
    $BundleDir = Join-Path $DistRoot "kairos-$Tag-windows"
    $ZipPath = Join-Path $DistRoot "kairos-$Tag-windows.zip"

    if (Test-Path $BundleDir) {
        Remove-Item -Recurse -Force $BundleDir
    }
    New-Item -ItemType Directory -Force -Path $BundleDir | Out-Null

    foreach ($bin in @("kairos-app.exe", "kairos-signal.exe", "import-fighter.exe", "validate-mod.exe")) {
        Copy-Item (Join-Path $Root "target\release\$bin") (Join-Path $BundleDir $bin)
    }
    Copy-Item (Join-Path $Root "launcher\src-tauri\target\release\kairos-launcher.exe") (Join-Path $BundleDir "kairos-launcher.exe")

    New-Item -ItemType Directory -Force -Path (Join-Path $BundleDir "mods") | Out-Null
    Copy-Item -Recurse -Force (Join-Path $Root "mods\base") (Join-Path $BundleDir "mods\base")
    Copy-Item -Recurse -Force (Join-Path $Root "mods\template") (Join-Path $BundleDir "mods\template")
    if (Test-Path (Join-Path $Root "mods\examples")) {
        Copy-Item -Recurse -Force (Join-Path $Root "mods\examples") (Join-Path $BundleDir "mods\examples")
    }
    Copy-Item -Recurse -Force (Join-Path $Root "locales") (Join-Path $BundleDir "locales")
    if (Test-Path (Join-Path $Root "assets")) {
        Copy-Item -Recurse -Force (Join-Path $Root "assets") (Join-Path $BundleDir "assets")
    }
    if (Test-Path (Join-Path $Root "design")) {
        Copy-Item -Recurse -Force (Join-Path $Root "design") (Join-Path $BundleDir "design")
    }
    Copy-Item -Recurse -Force (Join-Path $Root "deploy") (Join-Path $BundleDir "deploy")
    Copy-Item (Join-Path $Root "README.md") (Join-Path $BundleDir "README.md")
    Copy-Item (Join-Path $Root "README_PLAY.txt") (Join-Path $BundleDir "README_PLAY.txt")
    Copy-Item (Join-Path $Root "mods\base\CREDITS.md") (Join-Path $BundleDir "CREDITS.md")

    Get-ChildItem -Path $Root -Filter "LICENSE*" -File -ErrorAction SilentlyContinue | ForEach-Object {
        Copy-Item $_.FullName (Join-Path $BundleDir $_.Name)
    }
    foreach ($legalDoc in @("THIRD_PARTY_LICENSES.md", "MODDING_TERMS.md")) {
        $legalPath = Join-Path $Root $legalDoc
        if (Test-Path $legalPath) {
            Copy-Item $legalPath (Join-Path $BundleDir $legalDoc)
        }
    }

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
