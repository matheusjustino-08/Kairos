#!/usr/bin/env pwsh
param(
    [string]$ConfigFile = "",
    [switch]$Interactive,
    [switch]$DryRun
)
Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$Root = Resolve-Path (Join-Path $PSScriptRoot "..")
if ([string]::IsNullOrWhiteSpace($ConfigFile)) {
    $ConfigFile = Join-Path $Root ".env.deploy.local"
}
$Utf8NoBom = [System.Text.UTF8Encoding]::new($false)

function Load-DotEnv([string]$Path) {
    $map = @{}
    if (-not (Test-Path $Path)) { return $map }
    foreach ($rawLine in Get-Content -Path $Path -Encoding UTF8) {
        $line = $rawLine.Trim()
        if ([string]::IsNullOrWhiteSpace($line) -or $line.StartsWith("#")) { continue }
        $eq = $line.IndexOf("=")
        if ($eq -lt 1) { continue }
        $k = $line.Substring(0, $eq).Trim()
        $v = $line.Substring($eq + 1).Trim()
        if (($v.StartsWith('"') -and $v.EndsWith('"')) -or ($v.StartsWith("'") -and $v.EndsWith("'"))) {
            if ($v.Length -ge 2) { $v = $v.Substring(1, $v.Length - 2) }
        }
        $map[$k] = $v
    }
    return $map
}

function Get-Cfg([hashtable]$Map, [string]$Key, [string]$DefaultVal = "") {
    if ($Map.ContainsKey($Key) -and -not [string]::IsNullOrWhiteSpace([string]$Map[$Key])) {
        return ([string]$Map[$Key]).Trim()
    }
    $envVal = [Environment]::GetEnvironmentVariable($Key)
    if (-not [string]::IsNullOrWhiteSpace($envVal)) {
        return $envVal.Trim()
    }
    return $DefaultVal
}

function Prompt-Cfg([hashtable]$Map, [string]$Key, [string]$Label, [string]$DefaultVal = "", [switch]$Secret) {
    $cur = Get-Cfg $Map $Key $DefaultVal
    if (-not $Interactive) { return $cur }
    if (-not [string]::IsNullOrWhiteSpace($cur) -and $cur -ne $DefaultVal) {
        return $cur
    }
    $hint = if ($cur) { " [$cur]" } else { "" }
    if ($Secret) {
        $sec = Read-Host "$Label$hint (Enter para pular)" -AsSecureString
        if ($sec.Length -gt 0) {
            $bstr = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($sec)
            try { return [Runtime.InteropServices.Marshal]::PtrToStringAuto($bstr).Trim() }
            finally { [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($bstr) }
        }
        return $cur
    }
    $ans = Read-Host "$Label$hint (Enter para manter/pular)"
    if ([string]::IsNullOrWhiteSpace($ans)) { return $cur }
    return $ans.Trim()
}

Write-Host "=================================================================="
Write-Host " KAIROS v1.0 // AUTO-DEPLOY COMPLETO (SUPABASE + RENDER + R2 + GH)"
Write-Host "=================================================================="
if ($DryRun) { Write-Host "[DRY-RUN] Simulando passos sem alterar nuvem ou arquivos." -ForegroundColor Yellow }

if (-not (Test-Path $ConfigFile) -and -not $Interactive -and -not $DryRun) {
    Write-Host "[INFO] Arquivo '$ConfigFile' nao encontrado. Entrando em modo interativo..." -ForegroundColor Cyan
    $Interactive = $true
}

$cfg = Load-DotEnv $ConfigFile

$SUPABASE_URL             = Prompt-Cfg $cfg "SUPABASE_URL"             "Supabase URL (https://xxxx.supabase.co)" ""
$SUPABASE_ACCESS_TOKEN    = Prompt-Cfg $cfg "SUPABASE_ACCESS_TOKEN"    "Supabase Access Token (dashboard/account/tokens)" "" -Secret
$SUPABASE_ANON_KEY        = Prompt-Cfg $cfg "SUPABASE_ANON_KEY"        "Supabase Anon Key (deixe vazio se passou token)" ""
$SUPABASE_SERVICE_ROLE_KEY= Prompt-Cfg $cfg "SUPABASE_SERVICE_ROLE_KEY" "Supabase Service Role Key (vazio se passou token)" "" -Secret

$RENDER_API_KEY           = Prompt-Cfg $cfg "RENDER_API_KEY"           "Render API Key (dashboard.render.com/u/settings#api-keys)" "" -Secret
$RENDER_SERVICE_NAME      = Get-Cfg $cfg "RENDER_SERVICE_NAME" "kairos-signal"
$SIGNALING_HTTP_URL       = Prompt-Cfg $cfg "SIGNALING_HTTP_URL"       "URL HTTP do kairos-signal no Render" "https://kairos-signal.onrender.com"

$CLOUDFLARE_API_TOKEN     = Prompt-Cfg $cfg "CLOUDFLARE_API_TOKEN"     "Cloudflare API Token (Workers + R2)" "" -Secret
$CLOUDFLARE_ACCOUNT_ID    = Prompt-Cfg $cfg "CLOUDFLARE_ACCOUNT_ID"    "Cloudflare Account ID" ""
$R2_BUCKET                = Prompt-Cfg $cfg "R2_BUCKET"                "Nome do bucket R2" "kairos-mods"
$R2_PUBLIC_URL            = Prompt-Cfg $cfg "R2_PUBLIC_URL"            "URL publica do bucket R2 (opcional)" ""
$MOD_SUBMIT_API           = Get-Cfg $cfg "MOD_SUBMIT_API" ""

$DISCORD_URL              = Prompt-Cfg $cfg "DISCORD_URL"              "Link do Discord oficial (opcional)" ""
$ITCH_URL                 = Prompt-Cfg $cfg "ITCH_URL"                 "Link da pagina itch.io (opcional)" ""
$KOFI_URL                 = Prompt-Cfg $cfg "KOFI_URL"                 "Link do Ko-fi (opcional)" ""
$GITHUB_SPONSORS_URL      = Prompt-Cfg $cfg "GITHUB_SPONSORS_URL"      "Link do GitHub Sponsors (opcional)" ""

$GITHUB_REPO              = Get-Cfg $cfg "GITHUB_REPO" "matheusjustino-08/Kairos"
$TRIGGER_SITE_DEPLOY      = (Get-Cfg $cfg "TRIGGER_SITE_DEPLOY" "true").ToLowerInvariant() -ne "false"
$RELEASE_TAG              = Get-Cfg $cfg "RELEASE_TAG" ""

# ------------------------------------------------------------------------------
# ETAPA 1: SUPABASE MANAGEMENT API (Chaves + Schema SQL automatico)
# ------------------------------------------------------------------------------
Write-Host "`n[1/6] Supabase..." -ForegroundColor Cyan
if (-not [string]::IsNullOrWhiteSpace($SUPABASE_URL) -and -not [string]::IsNullOrWhiteSpace($SUPABASE_ACCESS_TOKEN)) {
    if ($SUPABASE_URL -match "^https?://([a-z0-9-]+)\.supabase\.co") {
        $sbRef = $Matches[1]
        $sbHeaders = @{
            "Authorization" = "Bearer $SUPABASE_ACCESS_TOKEN"
            "Content-Type"  = "application/json"
            "Accept"        = "application/json"
        }
        if ([string]::IsNullOrWhiteSpace($SUPABASE_ANON_KEY) -or [string]::IsNullOrWhiteSpace($SUPABASE_SERVICE_ROLE_KEY)) {
            if ($DryRun) {
                Write-Host "  [DRY-RUN] GET https://api.supabase.com/v1/projects/$sbRef/api-keys?reveal=true"
            } else {
                Write-Host "  -> Buscando chaves anon & service_role via Management API ($sbRef)..."
                $keysResp = Invoke-RestMethod -Method Get -Uri "https://api.supabase.com/v1/projects/$sbRef/api-keys?reveal=true" -Headers $sbHeaders -TimeoutSec 20
                foreach ($k in $keysResp) {
                    if ($k.name -eq "anon" -and [string]::IsNullOrWhiteSpace($SUPABASE_ANON_KEY)) {
                        $SUPABASE_ANON_KEY = [string]$k.api_key
                    }
                    if ($k.name -eq "service_role" -and [string]::IsNullOrWhiteSpace($SUPABASE_SERVICE_ROLE_KEY)) {
                        $SUPABASE_SERVICE_ROLE_KEY = [string]$k.api_key
                    }
                }
                Write-Host "  [OK] Chaves Supabase obtidas automaticamente." -ForegroundColor Green
            }
        }
        $schemaPath = Join-Path $Root "deploy\supabase\schema.sql"
        if (Test-Path $schemaPath) {
            if ($DryRun) {
                Write-Host "  [DRY-RUN] POST https://api.supabase.com/v1/projects/$sbRef/database/query (< $schemaPath)"
            } else {
                Write-Host "  -> Aplicando deploy/supabase/schema.sql no Postgres..."
                $sqlRaw = [System.IO.File]::ReadAllText($schemaPath, [System.Text.Encoding]::UTF8)
                $sqlBody = @{ query = [string]$sqlRaw } | ConvertTo-Json -Depth 3
                $null = Invoke-RestMethod -Method Post -Uri "https://api.supabase.com/v1/projects/$sbRef/database/query" -Headers $sbHeaders -Body ([System.Text.Encoding]::UTF8.GetBytes($sqlBody)) -TimeoutSec 30
                Write-Host "  [OK] Tabelas e policies SQL aplicadas no Supabase." -ForegroundColor Green
            }
        }
    } else {
        Write-Host "  [WARN] SUPABASE_URL '$SUPABASE_URL' nao segue https://<ref>.supabase.co; pulando API automatica." -ForegroundColor Yellow
    }
} elseif (-not [string]::IsNullOrWhiteSpace($SUPABASE_URL)) {
    Write-Host "  [WARN] Sem SUPABASE_ACCESS_TOKEN: usando chaves manuais e assumindo schema.sql ja executado." -ForegroundColor Yellow
} else {
    Write-Host "  [SKIP] Supabase nao configurado (modo Convidado + JSON local continuam ativos)."
}

# ------------------------------------------------------------------------------
# ETAPA 2: RENDER API (Injeta env vars no kairos-signal e dispara deploy)
# ------------------------------------------------------------------------------
Write-Host "`n[2/6] Render.com ($RENDER_SERVICE_NAME)..." -ForegroundColor Cyan
if (-not [string]::IsNullOrWhiteSpace($RENDER_API_KEY)) {
    $rHeaders = @{
        "Authorization" = "Bearer $RENDER_API_KEY"
        "Content-Type"  = "application/json"
        "Accept"        = "application/json"
    }
    if ($DryRun) {
        Write-Host "  [DRY-RUN] GET https://api.render.com/v1/services + PUT SUPABASE_URL/SUPABASE_SERVICE_ROLE_KEY + POST /deploys"
    } else {
        $svcList = Invoke-RestMethod -Method Get -Uri "https://api.render.com/v1/services?limit=20" -Headers $rHeaders -TimeoutSec 20
        $targetSvc = $null
        foreach ($entry in $svcList) {
            $svcObj = if ($entry.PSObject.Properties["service"]) { $entry.service } else { $entry }
            if ($svcObj.name -eq $RENDER_SERVICE_NAME -or $svcObj.name -like "*$RENDER_SERVICE_NAME*") {
                $targetSvc = $svcObj
                break
            }
        }
        if ($null -eq $targetSvc) {
            Write-Host "  [WARN] Servico '$RENDER_SERVICE_NAME' nao encontrado na conta Render. Crie uma vez via Blueprint em render.com." -ForegroundColor Yellow
        } else {
            $srvId = [string]$targetSvc.id
            if ($targetSvc.serviceDetails -and $targetSvc.serviceDetails.url) {
                $SIGNALING_HTTP_URL = ([string]$targetSvc.serviceDetails.url).TrimEnd('/')
            }
            Write-Host "  -> Servico encontrado: $srvId ($SIGNALING_HTTP_URL)"
            if (-not [string]::IsNullOrWhiteSpace($SUPABASE_URL) -and -not [string]::IsNullOrWhiteSpace($SUPABASE_SERVICE_ROLE_KEY)) {
                foreach ($kv in @(@("SUPABASE_URL", $SUPABASE_URL), @("SUPABASE_SERVICE_ROLE_KEY", $SUPABASE_SERVICE_ROLE_KEY))) {
                    $envBody = @{ value = $kv[1] } | ConvertTo-Json -Depth 2
                    $null = Invoke-RestMethod -Method Put -Uri "https://api.render.com/v1/services/$srvId/env-vars/$($kv[0])" -Headers $rHeaders -Body $envBody -TimeoutSec 20
                }
                Write-Host "  [OK] Variaveis SUPABASE_* gravadas no Render." -ForegroundColor Green
            }
            $deployBody = @{ clearCache = "do_not_clear" } | ConvertTo-Json
            $null = Invoke-RestMethod -Method Post -Uri "https://api.render.com/v1/services/$srvId/deploys" -Headers $rHeaders -Body $deployBody -TimeoutSec 20
            Write-Host "  [OK] Deploy do kairos-signal disparado no Render." -ForegroundColor Green
        }
    }
} else {
    Write-Host "  [SKIP] Sem RENDER_API_KEY (autoDeploy via git push continua ativo se o Blueprint ja existir)."
}

# ------------------------------------------------------------------------------
# ETAPA 3: CLOUDFLARE R2 + WORKER `kairos-mod-submit`
# ------------------------------------------------------------------------------
Write-Host "`n[3/6] Cloudflare R2 & Worker..." -ForegroundColor Cyan
if (-not [string]::IsNullOrWhiteSpace($CLOUDFLARE_API_TOKEN) -and -not [string]::IsNullOrWhiteSpace($CLOUDFLARE_ACCOUNT_ID)) {
    $workerDir = Join-Path $Root "deploy\workers\mod-submit"
    $wranglerTomlPath = Join-Path $workerDir "wrangler.toml"
    if ($DryRun) {
        Write-Host "  [DRY-RUN] npx wrangler r2 bucket create $R2_BUCKET + wrangler deploy em $workerDir"
    } else {
        $prevToken = $env:CLOUDFLARE_API_TOKEN
        $prevAcc = $env:CLOUDFLARE_ACCOUNT_ID
        $env:CLOUDFLARE_API_TOKEN = $CLOUDFLARE_API_TOKEN
        $env:CLOUDFLARE_ACCOUNT_ID = $CLOUDFLARE_ACCOUNT_ID
        try {
            if (Test-Path $wranglerTomlPath) {
                $wt = Get-Content -Raw $wranglerTomlPath -Encoding UTF8
                $wtUpdated = [Regex]::Replace($wt, 'bucket_name\s*=\s*"[^"]*"', "bucket_name = `"$R2_BUCKET`"")
                [System.IO.File]::WriteAllText($wranglerTomlPath, $wtUpdated, $Utf8NoBom)
            }
            Write-Host "  -> Garantindo bucket R2 '$R2_BUCKET'..."
            $null = & npx --yes wrangler r2 bucket create $R2_BUCKET 2>&1
            if (-not (Test-Path (Join-Path $workerDir "node_modules"))) {
                Write-Host "  -> Instalando dependencias do Worker..."
                & npm --prefix $workerDir install --no-audit --no-fund
                if ($LASTEXITCODE -ne 0) { throw "npm install no Worker falhou" }
            }
            Write-Host "  -> Publicando Worker kairos-mod-submit..."
            Push-Location $workerDir
            try {
                $wOut = & npx --yes wrangler deploy 2>&1 | Out-String
                if ($LASTEXITCODE -ne 0) { throw "wrangler deploy falhou: $wOut" }
                if ($wOut -match "https://[a-zA-Z0-9._-]+\.workers\.dev") {
                    $MOD_SUBMIT_API = $Matches[0].TrimEnd('/')
                    Write-Host "  [OK] Worker publicado em $MOD_SUBMIT_API" -ForegroundColor Green
                } else {
                    Write-Host "  [OK] Worker publicado (confira a URL workers.dev no output)." -ForegroundColor Green
                }
            } finally {
                Pop-Location
            }
        } finally {
            $env:CLOUDFLARE_API_TOKEN = $prevToken
            $env:CLOUDFLARE_ACCOUNT_ID = $prevAcc
        }
    }
} else {
    Write-Host "  [SKIP] Cloudflare nao configurado (envio de mods no site usa GitHub Issue pré-preenchida)."
}

# ------------------------------------------------------------------------------
# ETAPA 4: GRAVAR CONFIG LOCAIS (.env.production.local + site.config.json)
# ------------------------------------------------------------------------------
Write-Host "`n[4/6] Sincronizando arquivos locais..." -ForegroundColor Cyan
$envProdPath = Join-Path $Root ".env.production.local"
$siteCfgPath = Join-Path $Root "site\site.config.json"
$tokensPath  = Join-Path $Root "design\tokens.json"

if ($DryRun) {
    Write-Host "  [DRY-RUN] Escreveria $envProdPath e atualizaria URLs publicas em $siteCfgPath"
} else {
    $envLines = @(
        "# Generated automatically by tools/auto_deploy.ps1 (DO NOT COMMIT)",
        "SUPABASE_URL=$SUPABASE_URL",
        "SUPABASE_SERVICE_ROLE_KEY=$SUPABASE_SERVICE_ROLE_KEY",
        "NEXT_PUBLIC_SUPABASE_URL=$SUPABASE_URL",
        "NEXT_PUBLIC_SUPABASE_ANON_KEY=$SUPABASE_ANON_KEY",
        "VITE_SUPABASE_URL=$SUPABASE_URL",
        "VITE_SUPABASE_ANON_KEY=$SUPABASE_ANON_KEY",
        "NEXT_PUBLIC_SIGNALING_HTTP_URL=$SIGNALING_HTTP_URL",
        "NEXT_PUBLIC_MOD_SUBMIT_API=$MOD_SUBMIT_API",
        "R2_BUCKET=$R2_BUCKET",
        "R2_PUBLIC_URL=$R2_PUBLIC_URL",
        "NEXT_PUBLIC_KAIROS_DISCORD_URL=$DISCORD_URL",
        "NEXT_PUBLIC_KAIROS_ITCH_URL=$ITCH_URL",
        "NEXT_PUBLIC_KAIROS_KOFI_URL=$KOFI_URL",
        "NEXT_PUBLIC_KAIROS_SPONSORS_URL=$GITHUB_SPONSORS_URL",
        "VITE_KAIROS_DISCORD_URL=$DISCORD_URL",
        "KAIROS_DISCORD_URL=$DISCORD_URL"
    )
    [System.IO.File]::WriteAllText($envProdPath, ($envLines -join "`n") + "`n", $Utf8NoBom)

    $sc = Get-Content -Raw $siteCfgPath -Encoding UTF8 | ConvertFrom-Json
    $sc.signalingHttpUrl  = $SIGNALING_HTTP_URL
    $sc.discordUrl        = $DISCORD_URL
    $sc.itchUrl           = $ITCH_URL
    $sc.kofiUrl           = $KOFI_URL
    $sc.githubSponsorsUrl = $GITHUB_SPONSORS_URL
    [System.IO.File]::WriteAllText($siteCfgPath, ($sc | ConvertTo-Json -Depth 5) + "`n", $Utf8NoBom)

    if (-not [string]::IsNullOrWhiteSpace($DISCORD_URL) -or -not [string]::IsNullOrWhiteSpace($ITCH_URL) -or -not [string]::IsNullOrWhiteSpace($KOFI_URL) -or -not [string]::IsNullOrWhiteSpace($GITHUB_SPONSORS_URL)) {
        $tk = Get-Content -Raw $tokensPath -Encoding UTF8 | ConvertFrom-Json
        if (-not [string]::IsNullOrWhiteSpace($DISCORD_URL)) { $tk.links.discordUrl = $DISCORD_URL }
        if (-not [string]::IsNullOrWhiteSpace($ITCH_URL)) { $tk.links.itchUrl = $ITCH_URL }
        if (-not [string]::IsNullOrWhiteSpace($KOFI_URL)) { $tk.links.kofiUrl = $KOFI_URL }
        if (-not [string]::IsNullOrWhiteSpace($GITHUB_SPONSORS_URL)) { $tk.links.githubSponsorsUrl = $GITHUB_SPONSORS_URL }
        [System.IO.File]::WriteAllText($tokensPath, ($tk | ConvertTo-Json -Depth 5) + "`n", $Utf8NoBom)
    }
    Write-Host "  [OK] .env.production.local e site/site.config.json sincronizados." -ForegroundColor Green
}

# ------------------------------------------------------------------------------
# ETAPA 5: GITHUB ACTIONS VARIABLES + PUSH + WORKFLOWS
# ------------------------------------------------------------------------------
Write-Host "`n[5/6] GitHub Repository Variables & Workflows..." -ForegroundColor Cyan
$ghCmd = Get-Command gh -ErrorAction SilentlyContinue
if ($null -eq $ghCmd) {
    Write-Host "  [WARN] GitHub CLI (gh) nao encontrado. Instale 'winget install GitHub.cli' para automacao total." -ForegroundColor Yellow
} elseif ($DryRun) {
    Write-Host "  [DRY-RUN] Configuraria variaveis PUBLICAS via 'gh variable set --repo $GITHUB_REPO', faria push de config e dispararia deploy-site.yml"
} else {
    $null = & gh auth status 2>&1
    if ($LASTEXITCODE -ne 0) {
        Write-Host "  -> Fazendo login no GitHub CLI..."
        & gh auth login
    }
    $ghVars = @(
        @("NEXT_PUBLIC_SUPABASE_URL", $SUPABASE_URL),
        @("NEXT_PUBLIC_SUPABASE_ANON_KEY", $SUPABASE_ANON_KEY),
        @("VITE_SUPABASE_URL", $SUPABASE_URL),
        @("VITE_SUPABASE_ANON_KEY", $SUPABASE_ANON_KEY),
        @("NEXT_PUBLIC_SIGNALING_HTTP_URL", $SIGNALING_HTTP_URL),
        @("NEXT_PUBLIC_MOD_SUBMIT_API", $MOD_SUBMIT_API),
        @("NEXT_PUBLIC_KAIROS_DISCORD_URL", $DISCORD_URL),
        @("NEXT_PUBLIC_KAIROS_ITCH_URL", $ITCH_URL),
        @("NEXT_PUBLIC_KAIROS_KOFI_URL", $KOFI_URL),
        @("NEXT_PUBLIC_KAIROS_SPONSORS_URL", $GITHUB_SPONSORS_URL),
        @("VITE_KAIROS_DISCORD_URL", $DISCORD_URL)
    )
    foreach ($pair in $ghVars) {
        $k = $pair[0]; $v = $pair[1]
        if (-not [string]::IsNullOrWhiteSpace($v)) {
            & gh variable set $k --repo $GITHUB_REPO --body $v
        }
    }
    Write-Host "  [OK] Variaveis publicas gravadas em GitHub -> Settings -> Actions -> Variables." -ForegroundColor Green

    Push-Location $Root
    try {
        $dirtyCfg = & git status --porcelain -- site/site.config.json design/tokens.json deploy/workers/mod-submit/wrangler.toml
        if ($dirtyCfg) {
            & git add site/site.config.json design/tokens.json deploy/workers/mod-submit/wrangler.toml
            & git commit -m "chore(deploy): sync public production urls and worker bucket"
        }
        $prevEap = $ErrorActionPreference
        $ErrorActionPreference = "Continue"
        try {
            & git push origin main 2>&1 | ForEach-Object { Write-Host "  $_" }
            $pushExit = $LASTEXITCODE
            if ($pushExit -ne 0) {
                & git -c http.sslBackend=openssl push origin main 2>&1 | ForEach-Object { Write-Host "  $_" }
                $pushExit = $LASTEXITCODE
            }
            if ($pushExit -ne 0) {
                throw "git push origin main falhou (exit $pushExit)"
            }
            if ($TRIGGER_SITE_DEPLOY) {
                Write-Host "  -> Disparando workflow deploy-site.yml (GitHub Pages)..."
                & gh workflow run deploy-site.yml --repo $GITHUB_REPO 2>&1 | Out-Null
                if ($LASTEXITCODE -eq 0) {
                    Write-Host "  [OK] Build do Site (GitHub Pages) iniciado no GitHub Actions." -ForegroundColor Green
                }
            }
        } finally {
            $ErrorActionPreference = $prevEap
        }
        if (-not [string]::IsNullOrWhiteSpace($RELEASE_TAG)) {
            & powershell -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "publish_v1.ps1") -Tag $RELEASE_TAG
        }
    } finally {
        Pop-Location
    }
}

# ------------------------------------------------------------------------------
# ETAPA 6: HEALTH CHECK FINAL
# ------------------------------------------------------------------------------
Write-Host "`n[6/6] Executando diagnostico final (tools/doctor.ps1)..." -ForegroundColor Cyan
& powershell -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "doctor.ps1")
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "`n[CONCLUIDO] Auto-deploy finalizado!" -ForegroundColor Green
