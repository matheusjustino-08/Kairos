#!/usr/bin/env pwsh
Set-StrictMode -Version Latest
$ErrorActionPreference = "Continue"

$Root = Resolve-Path (Join-Path $PSScriptRoot "..")
$script:Passes = 0
$script:Warns = 0
$script:Fails = 0

function Report([string]$Level, [string]$Area, [string]$Detail) {
    switch ($Level) {
        "PASS" { $script:Passes++; Write-Host "[PASS] $Area : $Detail" -ForegroundColor Green }
        "WARN" { $script:Warns++;  Write-Host "[WARN] $Area : $Detail" -ForegroundColor Yellow }
        "FAIL" { $script:Fails++;  Write-Host "[FAIL] $Area : $Detail" -ForegroundColor Red }
    }
}

Write-Host "=== KAIROS Ecosystem Health Doctor ==="

foreach ($cmd in @("cargo", "rustc", "node", "npm", "git")) {
    $found = Get-Command $cmd -ErrorAction SilentlyContinue
    if ($found) {
        Report "PASS" "Toolchain/$cmd" $found.Source
    } else {
        Report "FAIL" "Toolchain/$cmd" "Not found on PATH"
    }
}

$iscc = Get-Command ISCC.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -First 1
if (-not $iscc -and (Test-Path "C:\Program Files (x86)\Inno Setup 6\ISCC.exe")) {
    $iscc = "C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
}
if ($iscc) {
    Report "PASS" "Installer/InnoSetup" $iscc
} else {
    Report "WARN" "Installer/InnoSetup" "ISCC.exe not installed locally (CI installs it on windows-latest)"
}

$baseManifest = Join-Path $Root "mods\base\manifest.toml"
$modsIndex = Join-Path $Root "site\public\mods-index.json"
if (Test-Path $baseManifest) { Report "PASS" "Content/BaseMod" $baseManifest } else { Report "FAIL" "Content/BaseMod" "Missing mods/base/manifest.toml" }
if (Test-Path $modsIndex)    { Report "PASS" "Site/ModsIndex"  $modsIndex }    else { Report "FAIL" "Site/ModsIndex"  "Missing site/public/mods-index.json" }

$envFile = Join-Path $Root ".env.production.local"
$modSubmitApi = ""
if (Test-Path $envFile) {
    Report "PASS" "Config/EnvLocal" ".env.production.local present"
    foreach ($line in Get-Content -Path $envFile -Encoding UTF8) {
        if ($line -match "^\s*NEXT_PUBLIC_MOD_SUBMIT_API\s*=\s*(.+)$") {
            $modSubmitApi = $Matches[1].Trim().Trim('"').Trim("'")
        }
    }
} else {
    Report "WARN" "Config/EnvLocal" ".env.production.local absent (run tools/auto_deploy.ps1 or tools/setup_prod.ps1)"
}

$ghCli = Get-Command gh -ErrorAction SilentlyContinue
if ($ghCli) {
    $null = & gh auth status 2>&1
    if ($LASTEXITCODE -eq 0) {
        Report "PASS" "GitHubCLI/Auth" "Authenticated with gh"
    } else {
        Report "WARN" "GitHubCLI/Auth" "gh installed but not logged in (run 'gh auth login')"
    }
} else {
    Report "WARN" "GitHubCLI/Auth" "gh CLI not installed (optional for auto_deploy.ps1)"
}

$siteConfigPath = Join-Path $Root "site\site.config.json"
$sigUrl = "https://kairos-signal.onrender.com"
if (Test-Path $siteConfigPath) {
    $cfg = Get-Content -Raw $siteConfigPath | ConvertFrom-Json
    $sigUrl = ([string]$cfg.signalingHttpUrl).TrimEnd('/')
    Report "PASS" "SiteConfig" "signalingHttpUrl=$sigUrl"
    foreach ($optField in @("discordUrl", "itchUrl", "kofiUrl", "githubSponsorsUrl")) {
        $v = [string]$cfg.$optField
        if ([string]::IsNullOrWhiteSpace($v)) {
            Report "WARN" "SiteLinks/$optField" "Empty (safely hidden on site until setup_prod.ps1)"
        } else {
            Report "PASS" "SiteLinks/$optField" $v
        }
    }
} else {
    Report "FAIL" "SiteConfig" "Missing site/site.config.json"
}

foreach ($ep in @("/healthz", "/ping")) {
    try {
        $res = Invoke-WebRequest -Uri "$sigUrl$ep" -TimeoutSec 6 -UseBasicParsing -ErrorAction Stop
        Report "PASS" "Signal$ep" "HTTP $($res.StatusCode)"
    } catch {
        Report "WARN" "Signal$ep" "Unreachable or cold-sleeping on Render ($($_.Exception.Message))"
    }
}

try {
    $relRes = Invoke-WebRequest -Uri "https://api.github.com/repos/matheusjustino-08/Kairos/releases/latest" -TimeoutSec 6 -UseBasicParsing -Headers @{ Accept = "application/vnd.github+json" } -ErrorAction Stop
    $relObj = $relRes.Content | ConvertFrom-Json
    Report "PASS" "GitHubReleases" "Latest tag $($relObj.tag_name)"
} catch {
    Report "WARN" "GitHubReleases" "No published release tag yet (run tools/publish_v1.ps1 when ready)"
}

if (-not [string]::IsNullOrWhiteSpace($modSubmitApi)) {
    try {
        $wRes = Invoke-WebRequest -Uri ($modSubmitApi.TrimEnd('/') + "/health") -TimeoutSec 6 -UseBasicParsing -ErrorAction Stop
        Report "PASS" "ModWorker/health" "HTTP $($wRes.StatusCode) ($modSubmitApi)"
    } catch {
        Report "WARN" "ModWorker/health" "Failed ($($_.Exception.Message))"
    }
}

Write-Host ""
Write-Host "Summary: $($script:Passes) PASS | $($script:Warns) WARN | $($script:Fails) FAIL"
if ($script:Fails -gt 0) { exit 1 }
exit 0
