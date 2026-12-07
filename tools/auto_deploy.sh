#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CONFIG_FILE="$ROOT/.env.deploy.local"
INTERACTIVE=0
DRY_RUN=0

while [ "$#" -gt 0 ]; do
  case "$1" in
    --config) CONFIG_FILE="$2"; shift 2 ;;
    --interactive|-i) INTERACTIVE=1; shift ;;
    --dry-run) DRY_RUN=1; shift ;;
    *) echo "Unknown arg: $1" >&2; exit 2 ;;
  esac
done

if [ ! -f "$CONFIG_FILE" ] && [ "$INTERACTIVE" -eq 0 ] && [ "$DRY_RUN" -eq 0 ]; then
  INTERACTIVE=1
fi

if [ -f "$CONFIG_FILE" ]; then
  set -a
  # shellcheck disable=SC1090
  source "$CONFIG_FILE"
  set +a
fi

prompt_if() {
  local var_name="$1" label="$2" def="${3:-}" secret="${4:-0}"
  local cur="${!var_name:-$def}"
  if [ "$INTERACTIVE" -eq 1 ] && { [ -z "$cur" ] || [ "$cur" = "$def" ]; }; then
    local val=""
    if [ "$secret" -eq 1 ]; then
      read -r -s -p "$label (Enter para pular): " val || true
      echo ""
    else
      read -r -p "$label [${cur}]: " val || true
    fi
    cur="${val:-$cur}"
  fi
  printf -v "$var_name" '%s' "$cur"
}

echo "=================================================================="
echo " KAIROS v1.0 // AUTO-DEPLOY COMPLETO (SUPABASE + RENDER + R2 + GH)"
echo "=================================================================="
[ "$DRY_RUN" -eq 1 ] && echo "[DRY-RUN] Simulando passos sem alterar nuvem ou arquivos."

prompt_if SUPABASE_URL "Supabase URL (https://xxxx.supabase.co)" "" 0
prompt_if SUPABASE_ACCESS_TOKEN "Supabase Access Token" "" 1
prompt_if SUPABASE_ANON_KEY "Supabase Anon Key (vazio se passou token)" "" 0
prompt_if SUPABASE_SERVICE_ROLE_KEY "Supabase Service Role Key (vazio se passou token)" "" 1
prompt_if RENDER_API_KEY "Render API Key" "" 1
RENDER_SERVICE_NAME="${RENDER_SERVICE_NAME:-kairos-signal}"
prompt_if SIGNALING_HTTP_URL "Render Signaling HTTP URL" "https://kairos-signal.onrender.com" 0
prompt_if CLOUDFLARE_API_TOKEN "Cloudflare API Token" "" 1
prompt_if CLOUDFLARE_ACCOUNT_ID "Cloudflare Account ID" "" 0
prompt_if R2_BUCKET "Nome do bucket R2" "kairos-mods" 0
prompt_if R2_PUBLIC_URL "URL publica do bucket R2" "" 0
MOD_SUBMIT_API="${MOD_SUBMIT_API:-}"
prompt_if DISCORD_URL "Discord URL (opcional)" "" 0
prompt_if ITCH_URL "itch.io URL (opcional)" "" 0
prompt_if KOFI_URL "Ko-fi URL (opcional)" "" 0
prompt_if GITHUB_SPONSORS_URL "GitHub Sponsors URL (opcional)" "" 0
GITHUB_REPO="${GITHUB_REPO:-matheusjustino-08/Kairos}"
TRIGGER_SITE_DEPLOY="${TRIGGER_SITE_DEPLOY:-true}"
RELEASE_TAG="${RELEASE_TAG:-}"

# Stage 1: Supabase
echo -e "\n[1/6] Supabase..."
if [ -n "$SUPABASE_URL" ] && [ -n "$SUPABASE_ACCESS_TOKEN" ]; then
  SB_REF="$(echo "$SUPABASE_URL" | sed -E 's#^https?://([a-z0-9-]+)\.supabase\.co.*#\1#')"
  if [ "$DRY_RUN" -eq 1 ]; then
    echo "  [DRY-RUN] GET /v1/projects/$SB_REF/api-keys?reveal=true + POST /database/query"
  elif command -v node >/dev/null 2>&1; then
    if [ -z "$SUPABASE_ANON_KEY" ] || [ -z "$SUPABASE_SERVICE_ROLE_KEY" ]; then
      KEYS_JSON="$(curl -fsSL -H "Authorization: Bearer $SUPABASE_ACCESS_TOKEN" "https://api.supabase.com/v1/projects/$SB_REF/api-keys?reveal=true")"
      [ -z "$SUPABASE_ANON_KEY" ] && SUPABASE_ANON_KEY="$(node -e 'const a=JSON.parse(process.argv[1]);console.log((a.find(x=>x.name==="anon")||{}).api_key||"")' "$KEYS_JSON")"
      [ -z "$SUPABASE_SERVICE_ROLE_KEY" ] && SUPABASE_SERVICE_ROLE_KEY="$(node -e 'const a=JSON.parse(process.argv[1]);console.log((a.find(x=>x.name==="service_role")||{}).api_key||"")' "$KEYS_JSON")"
      echo "  [OK] Chaves Supabase obtidas."
    fi
    SQL_PAYLOAD="$(node -e 'const fs=require("fs");console.log(JSON.stringify({query:fs.readFileSync(process.argv[1],"utf8")}))' "$ROOT/deploy/supabase/schema.sql")"
    curl -fsSL -X POST -H "Authorization: Bearer $SUPABASE_ACCESS_TOKEN" -H "Content-Type: application/json" -d "$SQL_PAYLOAD" "https://api.supabase.com/v1/projects/$SB_REF/database/query" >/dev/null
    echo "  [OK] Schema SQL aplicado."
  fi
fi

# Stage 2: Render
echo -e "\n[2/6] Render.com ($RENDER_SERVICE_NAME)..."
if [ -n "$RENDER_API_KEY" ]; then
  if [ "$DRY_RUN" -eq 1 ]; then
    echo "  [DRY-RUN] Render API env-vars + deploy para $RENDER_SERVICE_NAME"
  elif command -v node >/dev/null 2>&1; then
    SVCS="$(curl -fsSL -H "Authorization: Bearer $RENDER_API_KEY" "https://api.render.com/v1/services?limit=20")"
    SRV_INFO="$(node -e 'const a=JSON.parse(process.argv[1]),n=process.argv[2];for(const e of a){const s=e.service||e;if(s.name===n||String(s.name).includes(n)){console.log(s.id+"|"+((s.serviceDetails&&s.serviceDetails.url)||""));break}}' "$SVCS" "$RENDER_SERVICE_NAME")"
    if [ -n "$SRV_INFO" ]; then
      SRV_ID="${SRV_INFO%%|*}"
      SRV_URL="${SRV_INFO#*|}"
      [ -n "$SRV_URL" ] && SIGNALING_HTTP_URL="${SRV_URL%/}"
      if [ -n "$SUPABASE_URL" ] && [ -n "$SUPABASE_SERVICE_ROLE_KEY" ]; then
        for kv in "SUPABASE_URL=$SUPABASE_URL" "SUPABASE_SERVICE_ROLE_KEY=$SUPABASE_SERVICE_ROLE_KEY"; do
          k="${kv%%=*}"; v="${kv#*=}"
          BODY="$(node -e 'console.log(JSON.stringify({value:process.argv[1]}))' "$v")"
          curl -fsSL -X PUT -H "Authorization: Bearer $RENDER_API_KEY" -H "Content-Type: application/json" -d "$BODY" "https://api.render.com/v1/services/$SRV_ID/env-vars/$k" >/dev/null
        done
      fi
      curl -fsSL -X POST -H "Authorization: Bearer $RENDER_API_KEY" -H "Content-Type: application/json" -d '{"clearCache":"do_not_clear"}' "https://api.render.com/v1/services/$SRV_ID/deploys" >/dev/null
      echo "  [OK] Render atualizado e redeploy disparado."
    fi
  fi
fi

# Stage 3: Cloudflare R2 + Worker
echo -e "\n[3/6] Cloudflare R2 & Worker..."
if [ -n "$CLOUDFLARE_API_TOKEN" ] && [ -n "$CLOUDFLARE_ACCOUNT_ID" ]; then
  if [ "$DRY_RUN" -eq 1 ]; then
    echo "  [DRY-RUN] wrangler r2 bucket create $R2_BUCKET + wrangler deploy"
  else
    export CLOUDFLARE_API_TOKEN CLOUDFLARE_ACCOUNT_ID
    sed -i.bak -E "s/bucket_name = \"[^\"]*\"/bucket_name = \"${R2_BUCKET}\"/" "$ROOT/deploy/workers/mod-submit/wrangler.toml" && rm -f "$ROOT/deploy/workers/mod-submit/wrangler.toml.bak"
    npx --yes wrangler r2 bucket create "$R2_BUCKET" || true
    [ -d "$ROOT/deploy/workers/mod-submit/node_modules" ] || npm --prefix "$ROOT/deploy/workers/mod-submit" install --no-audit --no-fund
    W_OUT="$(cd "$ROOT/deploy/workers/mod-submit" && npx --yes wrangler deploy 2>&1)"
    W_URL="$(echo "$W_OUT" | grep -Eo 'https://[a-zA-Z0-9._-]+\.workers\.dev' | head -n1 || true)"
    [ -n "$W_URL" ] && MOD_SUBMIT_API="${W_URL%/}"
    echo "  [OK] Worker publicado: ${MOD_SUBMIT_API:-verifique URL}"
  fi
fi

# Stage 4: Local sync
echo -e "\n[4/6] Sincronizando arquivos locais..."
if [ "$DRY_RUN" -eq 0 ]; then
  cat > "$ROOT/.env.production.local" <<EOF
# Generated by tools/auto_deploy.sh (DO NOT COMMIT)
SUPABASE_URL=$SUPABASE_URL
SUPABASE_SERVICE_ROLE_KEY=$SUPABASE_SERVICE_ROLE_KEY
NEXT_PUBLIC_SUPABASE_URL=$SUPABASE_URL
NEXT_PUBLIC_SUPABASE_ANON_KEY=$SUPABASE_ANON_KEY
VITE_SUPABASE_URL=$SUPABASE_URL
VITE_SUPABASE_ANON_KEY=$SUPABASE_ANON_KEY
NEXT_PUBLIC_SIGNALING_HTTP_URL=$SIGNALING_HTTP_URL
NEXT_PUBLIC_MOD_SUBMIT_API=$MOD_SUBMIT_API
R2_BUCKET=$R2_BUCKET
R2_PUBLIC_URL=$R2_PUBLIC_URL
NEXT_PUBLIC_KAIROS_DISCORD_URL=$DISCORD_URL
NEXT_PUBLIC_KAIROS_ITCH_URL=$ITCH_URL
NEXT_PUBLIC_KAIROS_KOFI_URL=$KOFI_URL
NEXT_PUBLIC_KAIROS_SPONSORS_URL=$GITHUB_SPONSORS_URL
VITE_KAIROS_DISCORD_URL=$DISCORD_URL
KAIROS_DISCORD_URL=$DISCORD_URL
EOF
  if command -v node >/dev/null 2>&1; then
    node -e '
      const fs=require("fs");
      const p=process.argv[1];
      const sc=JSON.parse(fs.readFileSync(p,"utf8"));
      sc.signalingHttpUrl=process.argv[2];
      sc.discordUrl=process.argv[3];
      sc.itchUrl=process.argv[4];
      sc.kofiUrl=process.argv[5];
      sc.githubSponsorsUrl=process.argv[6];
      fs.writeFileSync(p,JSON.stringify(sc,null,2)+"\n");
    ' "$ROOT/site/site.config.json" "$SIGNALING_HTTP_URL" "$DISCORD_URL" "$ITCH_URL" "$KOFI_URL" "$GITHUB_SPONSORS_URL"
  fi
  echo "  [OK] .env.production.local e site.config.json atualizados."
fi

# Stage 5: GitHub Variables & Workflows
echo -e "\n[5/6] GitHub Actions..."
if command -v gh >/dev/null 2>&1 && [ "$DRY_RUN" -eq 0 ]; then
  gh auth status >/dev/null 2>&1 || gh auth login
  for kv in \
    "NEXT_PUBLIC_SUPABASE_URL=$SUPABASE_URL" \
    "NEXT_PUBLIC_SUPABASE_ANON_KEY=$SUPABASE_ANON_KEY" \
    "VITE_SUPABASE_URL=$SUPABASE_URL" \
    "VITE_SUPABASE_ANON_KEY=$SUPABASE_ANON_KEY" \
    "NEXT_PUBLIC_SIGNALING_HTTP_URL=$SIGNALING_HTTP_URL" \
    "NEXT_PUBLIC_MOD_SUBMIT_API=$MOD_SUBMIT_API" \
    "NEXT_PUBLIC_KAIROS_DISCORD_URL=$DISCORD_URL" \
    "NEXT_PUBLIC_KAIROS_ITCH_URL=$ITCH_URL" \
    "NEXT_PUBLIC_KAIROS_KOFI_URL=$KOFI_URL" \
    "NEXT_PUBLIC_KAIROS_SPONSORS_URL=$GITHUB_SPONSORS_URL" \
    "VITE_KAIROS_DISCORD_URL=$DISCORD_URL"; do
    k="${kv%%=*}"; v="${kv#*=}"
    [ -n "$v" ] && gh variable set "$k" --repo "$GITHUB_REPO" --body "$v"
  done
  cd "$ROOT"
  if [ -n "$(git status --porcelain -- site/site.config.json design/tokens.json deploy/workers/mod-submit/wrangler.toml)" ]; then
    git add site/site.config.json design/tokens.json deploy/workers/mod-submit/wrangler.toml
    git commit -m "chore(deploy): sync public production urls and worker bucket"
  fi
  git push origin main
  [ "$TRIGGER_SITE_DEPLOY" = "true" ] && gh workflow run deploy-site.yml --repo "$GITHUB_REPO" || true
  [ -n "$RELEASE_TAG" ] && bash "$ROOT/tools/publish_v1.sh" "$RELEASE_TAG" || true
fi

# Stage 6: Doctor
echo -e "\n[6/6] Diagnostico final..."
bash "$ROOT/tools/doctor.sh"
