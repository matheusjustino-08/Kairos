#!/usr/bin/env pwsh
param(
    [Parameter(Mandatory = $true)]
    [string]$ModDir,
    [string]$Category = "modpack",
    [string]$Author = "KAIROS Community"
)
Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$Root = Resolve-Path (Join-Path $PSScriptRoot "..\..")
Push-Location $Root
try {
    $StagingDir = Join-Path $Root "dist\mods"
    New-Item -ItemType Directory -Force -Path $StagingDir | Out-Null

    $TmpPack = Join-Path $StagingDir "staging_mod.kpack"
    $RawJson = cargo run -j 2 -p kairos-mod --bin validate-mod -- $ModDir --pack $TmpPack --json
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    $Report = $RawJson | ConvertFrom-Json
    if (-not $Report.valid) {
        throw "validate-mod failed for $ModDir"
    }

    $FileName = "$($Report.mod_id)-$($Report.version).kpack"
    $OutPack = Join-Path $StagingDir $FileName
    Move-Item -Force $TmpPack $OutPack
    $R2Key = "mods/$FileName"
    $SizeBytes = (Get-Item $OutPack).Length
    $SizeLabel = if ($SizeBytes -ge 1MB) { "$([Math]::Round($SizeBytes / 1MB, 1)) MB" } else { "$([Math]::Max(1, [Math]::Round($SizeBytes / 1KB))) KB" }

    if ($env:R2_BUCKET) {
        Write-Host "[R2] Uploading $OutPack -> $env:R2_BUCKET/$R2Key"
        npx --yes wrangler r2 object put "$($env:R2_BUCKET)/$R2Key" --file $OutPack --content-type "application/zip"
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    } else {
        Write-Host "[INFO] R2_BUCKET not set; packed locally at $OutPack"
    }

    $PublicBase = if ($env:R2_PUBLIC_URL) { $env:R2_PUBLIC_URL.TrimEnd('/') } else { "https://r2.kairos.example" }
    $DownloadUrl = "$PublicBase/$R2Key"

    $IndexPath = Join-Path $Root "site\public\mods-index.json"
    $Catalog = Get-Content -Raw -Encoding UTF8 $IndexPath | ConvertFrom-Json
    $Slug = $Report.mod_id -replace "_", "-"
    $Existing = $Catalog.mods | Where-Object { $_.id -eq $Report.mod_id } | Select-Object -First 1

    if ($Existing) {
        $Existing.version = $Report.version
        $Existing.modType = "$($Report.mod_type)".ToLower()
        $Existing.blake3LogicHash = $Report.logic_blake3
        $Existing.packageBlake3Hash = $Report.package_blake3
        $Existing.maxGlbTriangles = [int]$Report.max_glb_triangles
        $Existing.sizeLabel = $SizeLabel
        $Existing.r2Key = $R2Key
        if ($env:R2_PUBLIC_URL) { $Existing.downloadUrl = $DownloadUrl }
    } else {
        $Entry = [ordered]@{
            id = $Report.mod_id
            slug = $Slug
            name = $Report.name
            version = $Report.version
            modApi = [int]$Report.mod_api
            category = $Category
            modType = "$($Report.mod_type)".ToLower()
            author = $Author
            blake3LogicHash = $Report.logic_blake3
            packageBlake3Hash = $Report.package_blake3
            maxGlbTriangles = [int]$Report.max_glb_triangles
            sizeLabel = $SizeLabel
            downloadUrl = $DownloadUrl
            r2Key = $R2Key
            launcherUri = "kairos://mod/$($Report.mod_id)"
            summary = [ordered]@{
                en = "Verified community package ($($Report.mod_type))."
                "pt-BR" = "Pacote comunitario verificado ($($Report.mod_type))."
                es = "Paquete comunitario verificado ($($Report.mod_type))."
            }
            tags = @($Category, "$($Report.mod_type)".ToLower(), "r2")
        }
        $Catalog.mods += $Entry
    }

    $Catalog.generatedAt = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    $Catalog | ConvertTo-Json -Depth 10 | Set-Content -Encoding UTF8 $IndexPath
    Write-Host "[OK] Updated $IndexPath (logic=$($Report.logic_blake3), pkg=$($Report.package_blake3))"
} finally {
    Pop-Location
}
