#!/usr/bin/env pwsh
param(
    [string]$Tag = "v1.0.0"
)
Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$Root = Resolve-Path (Join-Path $PSScriptRoot "..")
Push-Location $Root
try {
    Write-Host "=== KAIROS v1.0 Release Publisher ($Tag) ==="

    $status = git status --porcelain
    if ($status) {
        Write-Error "Working tree is not clean. Commit or stash changes before tagging $Tag."
    }

    Write-Host "[1/5] Running workspace tests..."
    cargo test -j 2 --workspace
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "[2/5] Running headless determinism verification..."
    $h1 = cargo run -j 2 -p kairos-app -- --headless-check 1200 --hash-only
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    $h2 = cargo run -j 2 -p kairos-app -- --headless-check 1200 --hash-only
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    if ($h1.Trim() -ne $h2.Trim()) {
        Write-Error "Determinism mismatch: '$h1' vs '$h2'"
    }
    Write-Host "[OK] Determinism hash: $h1"

    Write-Host "[3/5] Building site & launcher..."
    npm --prefix site run typecheck
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    npm --prefix site run build
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    npm --prefix launcher run build
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    cargo test -j 2 --manifest-path launcher/src-tauri/Cargo.toml
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "[4/5] Running health doctor..."
    & powershell -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "doctor.ps1")
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "[5/5] Ready to tag '$Tag' and push to origin (triggers release.yml CI)."
    $confirm = Read-Host "Create & push tag '$Tag' now? [y/N]"
    if ($confirm.Trim().ToLowerInvariant() -ne "y") {
        Write-Host "Aborted by user. No tag created."
        exit 0
    }

    git tag -a $Tag -m "KAIROS $Tag Release"
    git push origin $Tag
    Write-Host "[OK] Tag $Tag pushed! Watch GitHub Actions -> Release workflow."
} finally {
    Pop-Location
}
